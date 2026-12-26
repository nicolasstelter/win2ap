#!/usr/bin/env node
/**
 * AirPlay 2 sender — reads PCM s16le 44100 stereo from TCP or stdin.
 */
const fs = require('fs');
const path = require('path');
const net = require('net');

const pkgRoot = path.dirname(require.resolve('@lox-audioserver/node-airplay-sender'));
const AirTunes = require(path.join(pkgRoot, 'core', 'index.js')).default;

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
const PREBUFFER_FRAMES = Math.max(1, Number(process.env.WIN2AP_PREBUFFER_FRAMES || 1));
const PREBUFFER_BYTES = PCM_FRAME_BYTES * PREBUFFER_FRAMES;
const PCM_PORT = Number(process.env.WIN2AP_PCM_PORT || 0);
const LATENCY_MS = Number(process.env.WIN2AP_LATENCY_MS || 80);
const LATENCY_FRAMES = Number(process.env.WIN2AP_LATENCY_FRAMES || 4410);
const msPackets = Math.max(4, Math.ceil((LATENCY_MS / 1000) * 44100 / 352));
const envRtpPackets = Number(process.env.WIN2AP_RTP_BUFFER_PACKETS || 0);
const PACKETS_IN_BUFFER = envRtpPackets >= 4 ? envRtpPackets : msPackets;
const STREAM_FLUSH_MS = 20;
let playbackClockSynced = false;

function syncPlaybackClock() {
  if (playbackClockSynced) return;
  playbackClockSynced = true;
  try {
    for (const key of Object.keys(airtunes.devices.devices)) {
      const dev = airtunes.devices.devices[key];
      dev?.audioOut?.resyncClock?.(LATENCY_FRAMES);
      break;
    }
  } catch { /* ignore */ }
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

function log(msg) {
  process.stderr.write(`${msg}\n`);
}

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
    // Drop oldest audio while pairing — keep ~2× pre-buffer, not unlimited.
    const maxStash = PREBUFFER_BYTES * 2;
    if (stash.length > maxStash) {
      stash = stash.subarray(stash.length - maxStash);
    }
    return;
  }

  if (!audioStarted) {
    if (stash.length < PCM_FRAME_BYTES) return;
    syncPlaybackClock();
    audioStarted = true;
    log(`Audio pre-buffer ready (${Math.round(stash.length / PCM_FRAME_BYTES)} frames).`);
  }

  let offset = 0;
  while (offset + PCM_FRAME_BYTES <= stash.length) {
    const frame = stash.subarray(offset, offset + PCM_FRAME_BYTES);
    if (!airtunes.write(frame)) break;
    framesSent += 1;
    offset += PCM_FRAME_BYTES;
  }
  if (offset > 0) stash = stash.subarray(offset);
}

function markReady() {
  if (ready) return;
  ready = true;
  if (stash.length > PREBUFFER_BYTES) {
    stash = stash.subarray(stash.length - PREBUFFER_BYTES);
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
    stream_latency: STREAM_FLUSH_MS,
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
  }
  if (status === 'pair_failed') {
    log('Pairing failed — wrong code, or wait 60s and retry (Apple TV rate-limits).');
    process.exit(1);
  }
  if (status === 'playing' || status === 'ready') markReady();
});

airtunes.on('buffer', (status) => {
  if (status === 'playing') markReady();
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
log(`Latency target ~${LATENCY_MS} ms (prebuffer ${PREBUFFER_FRAMES} frames, rtp buffer ${PACKETS_IN_BUFFER} packets).`);

airtunes.add(
  host,
  {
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
  },
  2,
  txt,
);

setInterval(() => {
  log(`[stats] source=${pcmSource} ready=${ready} audioStarted=${audioStarted} pcmBytes=${stdinBytes} stashBytes=${stash.length} framesSent=${framesSent}`);
}, 5000);

process.on('SIGINT', () => process.exit(0));
