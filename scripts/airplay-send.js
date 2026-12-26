#!/usr/bin/env node
/**
 * AirPlay 2 sender — reads PCM s16le 44100 stereo from TCP or stdin.
 */
const fs = require('fs');
const path = require('path');
const net = require('net');

const pkgRoot = path.dirname(require.resolve('@lox-audioserver/node-airplay-sender'));
const AirTunes = require(path.join(pkgRoot, 'core', 'index.js')).default;
const { applyConfig } = require(path.join(pkgRoot, 'utils', 'config.js'));

const args = process.argv.slice(2);
if (args.length < 1) {
  console.error('Usage: node airplay-send.js <host> [port] [--pin CODE] [--txt-file path] [--name LABEL]');
  process.exit(1);
}

const host = args[0];
let port = 7000;
let pin = process.env.WIN2AP_PIN || null;
let name = 'win2ap';
let txt = [];
let debug = true;

const PCM_FRAME_BYTES = 352 * 2 * 2;
const BASE_PREBUFFER_FRAMES = Math.max(1, Number(process.env.WIN2AP_PREBUFFER_FRAMES || 1));
const PCM_PORT = Number(process.env.WIN2AP_PCM_PORT || 0);
const LATENCY_MS = Number(process.env.WIN2AP_LATENCY_MS || 80);
const BASE_LATENCY_FRAMES = Number(process.env.WIN2AP_LATENCY_FRAMES || 4410);
const MAX_LATENCY_FRAMES = Number(process.env.WIN2AP_MAX_LATENCY_FRAMES || BASE_LATENCY_FRAMES * 6);
const msPackets = Math.max(4, Math.ceil((LATENCY_MS / 1000) * 44100 / 352));
const envRtpPackets = Number(process.env.WIN2AP_RTP_BUFFER_PACKETS || 0);
const PACKETS_IN_BUFFER = envRtpPackets >= 4 ? envRtpPackets : msPackets;
const BASE_STREAM_FLUSH_MS = Number(process.env.WIN2AP_STREAM_FLUSH_MS || 20);
const STREAMING_PRESET = (process.env.WIN2AP_STREAMING_PRESET || 'balanced').toLowerCase();
const STABILITY_ADAPT = process.env.WIN2AP_STABILITY_ADAPT !== '0' && STREAMING_PRESET !== 'fidelity';

let playbackClockSynced = false;
let pcmBackpressureActive = false;
let rtpBackpressureActive = false;
let reconnectAttempt = 0;
let reconnectTimer = null;
let pendingAirPlayReconnect = false;
const MAX_RECONNECT_ATTEMPTS = 40;

let stabilityTier = 0;
const stressEvents = [];
const tier1PromotionTimes = [];

function log(msg) {
  process.stderr.write(`${msg}\n`);
}

function emitHealth(episode, detail) {
  log(`[health] episode=${episode} detail=${detail}`);
}

function recordStress(kind) {
  if (!STABILITY_ADAPT) return;
  const now = Date.now();
  stressEvents.push({ t: now, kind });
  const cutoff60 = now - 60000;
  while (stressEvents.length && stressEvents[0].t < cutoff60) {
    stressEvents.shift();
  }
  evaluateTierUp(now);
}

function healthLog(episode, detail) {
  if (episode === 'rtp_backpressure' || episode === 'pcm_backpressure') {
    recordStress(episode);
  } else if (episode === 'disconnect') {
    recordStress('disconnect');
  } else if (episode === 'reconnecting') {
    recordStress('reconnecting');
  }
  emitHealth(episode, detail);
}

function effectiveLatencyFrames() {
  if (!STABILITY_ADAPT || stabilityTier === 0) return BASE_LATENCY_FRAMES;
  const mult = stabilityTier >= 2 ? 1.5 : 1.25;
  return Math.min(MAX_LATENCY_FRAMES, Math.round(BASE_LATENCY_FRAMES * mult));
}

function getPrebufferFrames() {
  if (!STABILITY_ADAPT) return BASE_PREBUFFER_FRAMES;
  if (stabilityTier >= 2) return Math.min(12, BASE_PREBUFFER_FRAMES + 4);
  if (stabilityTier >= 1) return Math.min(12, BASE_PREBUFFER_FRAMES + 2);
  return BASE_PREBUFFER_FRAMES;
}

function getPrebufferBytes() {
  return PCM_FRAME_BYTES * getPrebufferFrames();
}

function applyStabilityTier(tier) {
  if (!STABILITY_ADAPT || stabilityTier === tier) return;
  stabilityTier = tier;
  healthLog('stability_tier', `tier=${tier} reason=adaptive`);
  try {
    applyConfig({ stream_latency: tier >= 2 ? 30 : BASE_STREAM_FLUSH_MS });
  } catch { /* ignore */ }
  if (ready && audioStarted) {
    playbackClockSynced = false;
    syncPlaybackClock(true);
  }
}

function evaluateTierUp(now) {
  if (!STABILITY_ADAPT) return;
  const window = stressEvents.filter((e) => now - e.t < 60000);
  const pressure = window.filter((e) => e.kind === 'rtp_backpressure' || e.kind === 'pcm_backpressure').length;
  const disconnects = window.filter((e) => e.kind === 'disconnect').length;
  const reconnects = window.filter((e) => e.kind === 'reconnecting').length;

  for (let i = tier1PromotionTimes.length - 1; i >= 0; i--) {
    if (now - tier1PromotionTimes[i] >= 600000) tier1PromotionTimes.splice(i, 1);
  }
  const promotions10m = tier1PromotionTimes.length;

  if (stabilityTier < 2 && (reconnects >= 3 || promotions10m >= 2)) {
    applyStabilityTier(2);
    return;
  }
  if (stabilityTier < 1 && (pressure >= 3 || disconnects >= 1)) {
    applyStabilityTier(1);
    tier1PromotionTimes.push(now);
  }
}

function evaluateTierDown() {
  if (!STABILITY_ADAPT || stabilityTier === 0) return;
  const now = Date.now();
  const calmMs = 10 * 60 * 1000;
  const recentStress = stressEvents.some((e) => now - e.t < calmMs);
  if (!recentStress) {
    applyStabilityTier(stabilityTier - 1);
  }
}

function deviceOptions() {
  return {
    port,
    name,
    password: null,
    airplay2: true,
    volume: 100,
    forceAlac: true,
    alacEncoding: true,
    inputCodec: 'pcm',
    debug,
    log: (level, msg) => log(`[${level}] ${msg}`),
  };
}

function resetPlaybackFlags() {
  ready = false;
  audioStarted = false;
  playbackClockSynced = false;
  pcmBackpressureActive = false;
  rtpBackpressureActive = false;
}

function syncPlaybackClock(force) {
  if (playbackClockSynced && !force) return;
  playbackClockSynced = true;
  const frames = effectiveLatencyFrames();
  try {
    for (const key of Object.keys(airtunes.devices.devices)) {
      const dev = airtunes.devices.devices[key];
      dev?.audioOut?.resyncClock?.(frames);
      break;
    }
  } catch { /* ignore */ }
}

function scheduleReconnect(reason) {
  if (reconnectTimer) return;
  pendingAirPlayReconnect = true;
  if (reconnectAttempt >= MAX_RECONNECT_ATTEMPTS) {
    healthLog('give_up', `after ${reconnectAttempt} attempts (${reason})`);
    process.exit(1);
  }
  const delayMs = Math.min(8000, 750 * Math.pow(2, Math.min(reconnectAttempt, 4)));
  reconnectAttempt += 1;
  healthLog('reconnecting', `${reason}; retry in ${delayMs}ms (#${reconnectAttempt})`);
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    resetPlaybackFlags();
    airtunes.add(host, deviceOptions(), 2, txt);
  }, delayMs);
}

function trimReadyStash() {
  const maxReadyStash = getPrebufferBytes() * 16;
  if (stash.length > maxReadyStash) {
    stash = stash.subarray(stash.length - maxReadyStash);
    healthLog('pcm_backpressure', 'trimmed pcm stash to stay in sync');
  }
}

const deviceKey = `${host}:${port}`;
let lastTvAutoResumeAt = 0;
let tvResumeTimer = null;
let tvResumeResetAttempt = 0;

function getStreamDevice() {
  return airtunes.devices.devices[deviceKey] ?? airtunes.devices.devices[Object.keys(airtunes.devices.devices)[0]];
}

function resumeTvPlayback() {
  const now = Date.now();
  if (now - lastTvAutoResumeAt < 5000) return;

  const dev = getStreamDevice();
  if (!dev) return;

  const tryHeartbeat = () => {
    const rtsp = dev.rtsp;
    if (!rtsp || typeof rtsp.sendHeartBeat !== 'function') return false;
    try {
      rtsp.sendHeartBeat(() => {});
      return true;
    } catch {
      return false;
    }
  };

  let ok = false;
  if (dev.status === 'playing' || dev.status === 'ready') {
    ok = tryHeartbeat();
  }
  if (!ok) {
    try {
      dev.flush?.();
      ok = true;
    } catch { /* ignore */ }
  }
  if (!ok && tvResumeResetAttempt < 1) {
    tvResumeResetAttempt += 1;
    try {
      airtunes.reset();
      ok = true;
    } catch { /* ignore */ }
  }
  if (ok) {
    lastTvAutoResumeAt = now;
    tvResumeResetAttempt = 0;
    healthLog('recovered', 'tv_pause_auto_resume');
  }
}

function onAirPlaySessionReady() {
  if (pendingAirPlayReconnect) {
    pendingAirPlayReconnect = false;
    try {
      airtunes.reset();
    } catch { /* ignore */ }
    playbackClockSynced = false;
    audioStarted = false;
    syncPlaybackClock(true);
    healthLog('recovered', 'airplay_reconnect');
  }
  reconnectAttempt = 0;
  markReady();
}

function normalizeTxt(records) {
  return records.map((line) => {
    const eq = line.indexOf('=');
    if (eq < 0) return line;
    const key = line.slice(0, eq);
    let val = line.slice(eq + 1);
    if ((key === 'sf' || key === 'flags') && /^0x/i.test(val)) {
      val = String(parseInt(val, 16));
    }
    return `${key}=${val}`;
  });
}

for (let i = 1; i < args.length; i++) {
  if (args[i] === '--pin' && args[i + 1]) pin = args[++i];
  else if (args[i] === '--name' && args[i + 1]) name = args[++i];
  else if (args[i] === '--txt-file' && args[i + 1]) {
    txt = JSON.parse(fs.readFileSync(args[++i], 'utf8'));
  } else if (args[i] === '--txt' && args[i + 1]) {
    txt = args[++i].split(',').map((s) => s.trim()).filter(Boolean);
  } else if (args[i] === '--debug') {
    debug = true;
  } else if (!Number.isNaN(Number(args[i]))) port = Number(args[i]);
}

if (process.env.WIN2AP_TXT) {
  try { txt = JSON.parse(process.env.WIN2AP_TXT); } catch { /* ignore */ }
}

txt = normalizeTxt(txt);

const deviceKey = `${host}:${port}`;
let ready = false;
let pinSent = false;
let stash = Buffer.alloc(0);
let audioStarted = false;
let stdinBytes = 0;
let framesSent = 0;
let pcmSource = PCM_PORT ? 'tcp' : 'stdin';

function submitPin(code) {
  if (!code || pinSent) return;
  pinSent = true;
  pin = code;
  log(`Submitting pairing code ${code}…`);
  airtunes.setPasscode(deviceKey, code);
}

function startPinServer() {
  const listenPort = Number(process.env.WIN2AP_PIN_PORT || 0);
  if (!listenPort) return;

  const pinServer = net.createServer((sock) => {
    sock.once('data', (buf) => {
      submitPin(buf.toString('utf8').trim());
      sock.end();
    });
  });
  pinServer.listen(listenPort, '127.0.0.1');
}

function writeAlignedAudio(chunk) {
  if (chunk && chunk.length) {
    stdinBytes += chunk.length;
    if (stdinBytes === chunk.length) {
      log(`First PCM chunk received (${chunk.length} bytes via ${pcmSource}).`);
    }
    stash = stash.length ? Buffer.concat([stash, chunk]) : chunk;
  }
  if (!ready) {
    const maxStash = getPrebufferBytes() * 2;
    if (stash.length > maxStash) {
      stash = stash.subarray(stash.length - maxStash);
    }
    return;
  }

  trimReadyStash();

  const prebufferBytes = getPrebufferBytes();
  if (!audioStarted) {
    if (stash.length < prebufferBytes) return;
    syncPlaybackClock(false);
    audioStarted = true;
    log(`Audio pre-buffer ready (${Math.round(stash.length / PCM_FRAME_BYTES)} frames).`);
  }

  const stashFrames = Math.floor(stash.length / PCM_FRAME_BYTES);
  const pcmPressureThreshold = getPrebufferFrames() + 4;
  if (stashFrames > pcmPressureThreshold) {
    if (!pcmBackpressureActive) {
      pcmBackpressureActive = true;
      healthLog('pcm_backpressure', `stash holds ${stashFrames} frames`);
    }
  } else if (pcmBackpressureActive && stashFrames <= 2) {
    pcmBackpressureActive = false;
    healthLog('recovered', 'pcm pipeline caught up');
  }

  let offset = 0;
  while (offset + PCM_FRAME_BYTES <= stash.length) {
    const frame = stash.subarray(offset, offset + PCM_FRAME_BYTES);
    if (!airtunes.write(frame)) {
      if (!rtpBackpressureActive) {
        rtpBackpressureActive = true;
        healthLog('rtp_backpressure', 'RTP queue full');
      }
      break;
    }
    if (rtpBackpressureActive) {
      rtpBackpressureActive = false;
      healthLog('recovered', 'RTP queue drained');
    }
    framesSent += 1;
    offset += PCM_FRAME_BYTES;
  }
  if (offset > 0) stash = stash.subarray(offset);
}

function markReady() {
  if (ready) return;
  ready = true;
  const prebufferBytes = getPrebufferBytes();
  if (stash.length > prebufferBytes) {
    stash = stash.subarray(stash.length - prebufferBytes);
  }
  log('READY');
  log('Connected — streaming PC audio.');
  writeAlignedAudio(Buffer.alloc(0));
}

function attachPcmStream(stream, label) {
  pcmSource = label;
  stream.on('data', (chunk) => writeAlignedAudio(chunk));
  stream.on('end', () => {
    log(`PCM stream ended (${label}).`);
    airtunes.stopAll();
    process.exit(0);
  });
  stream.on('error', (err) => log(`PCM stream error (${label}): ${err.message}`));
}

function startPcmServer() {
  if (!PCM_PORT) return;

  const pcmServer = net.createServer((sock) => {
    log(`PCM client connected (${sock.remoteAddress}:${sock.remotePort}).`);
    attachPcmStream(sock, 'tcp');
  });
  pcmServer.on('error', (err) => log(`PCM server error: ${err.message}`));
  pcmServer.listen(PCM_PORT, '127.0.0.1', () => {
    log(`PCM_READY port=${PCM_PORT}`);
  });
}

function startStdinPcm() {
  process.stdin.on('data', (chunk) => writeAlignedAudio(chunk));
  process.stdin.on('end', () => {
    airtunes.stopAll();
    process.exit(0);
  });
  if (process.stdin.isPaused()) {
    process.stdin.resume();
  }
}

startPinServer();
startPcmServer();
if (!PCM_PORT) {
  startStdinPcm();
}

const airtunes = new AirTunes({
  packetSize: 1416,
  config: {
    packets_in_buffer: PACKETS_IN_BUFFER,
    stream_latency: BASE_STREAM_FLUSH_MS,
  },
});

airtunes.on('device', (key, status, desc) => {
  log(`[device] ${key} → ${status}${desc ? ' — ' + desc : ''}`);
  if (status === 'need_password') {
    if (pin) submitPin(pin);
    else {
      log('NEED_PIN');
      log('Enter the 4-digit code shown on your Apple TV.');
    }
    return;
  }
  if (status === 'pair_failed') {
    log('Pairing failed — wrong code, or wait 60s and retry (Apple TV rate-limits).');
    process.exit(1);
  }
  if (status === 'stopped') {
    healthLog('disconnect', desc || status);
    scheduleReconnect(desc || 'stopped');
    return;
  }
  if (status === 'playing' || status === 'ready') {
    onAirPlaySessionReady();
  }
});

airtunes.on('buffer', (status) => {
  if (status === 'playing') onAirPlaySessionReady();
});

airtunes.on('drain', () => {
  if (ready) writeAlignedAudio(Buffer.alloc(0));
});

airtunes.on('error', (err) => {
  log(`[error] ${err}`);
});

if (txt.length) {
  log(`Using ${txt.length} mDNS TXT record(s).`);
} else {
  log('WARNING: no TXT records — run discover first.');
}
log(
  `Latency target ~${LATENCY_MS} ms (prebuffer ${BASE_PREBUFFER_FRAMES} frames, rtp buffer ${PACKETS_IN_BUFFER} packets, ` +
    `preset=${STREAMING_PRESET} stability_adapt=${STABILITY_ADAPT ? 1 : 0}).`,
);

global.__win2apTvEventCallback = (kind) => {
  if (kind !== 'pause') return;
  if (tvResumeTimer) clearTimeout(tvResumeTimer);
  tvResumeTimer = setTimeout(() => {
    tvResumeTimer = null;
    resumeTvPlayback();
  }, 300);
};

airtunes.add(host, deviceOptions(), 2, txt);

setInterval(() => {
  log(
    `[stats] source=${pcmSource} ready=${ready} audioStarted=${audioStarted} stabilityTier=${stabilityTier} ` +
      `pcmBytes=${stdinBytes} stashBytes=${stash.length} framesSent=${framesSent} latencyFrames=${effectiveLatencyFrames()}`,
  );
  evaluateTierDown();
}, 5000);

process.on('SIGINT', () => process.exit(0));