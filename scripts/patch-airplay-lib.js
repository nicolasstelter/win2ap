#!/usr/bin/env node
/**
 * Patches @lox-audioserver/node-airplay-sender for Apple TV AirPlay 2.
 */
const fs = require('fs');
const path = require('path');

const distRoot = path.dirname(require.resolve('@lox-audioserver/node-airplay-sender'));

const rtspTargets = [
  path.join(distRoot, 'core', 'rtsp.js'),
  path.join(distRoot, 'esm', 'core', 'rtsp.js'),
];

const airtunesTargets = [
  path.join(distRoot, 'core', 'deviceAirtunes.js'),
  path.join(distRoot, 'esm', 'core', 'deviceAirtunes.js'),
];

const circularTargets = [
  path.join(distRoot, 'utils', 'circularBuffer.js'),
  path.join(distRoot, 'esm', 'utils', 'circularBuffer.js'),
];

const helper = `
function __winAirPlayLocalMac() {
  const os = require('os');
  for (const name of Object.keys(os.networkInterfaces())) {
    for (const net of os.networkInterfaces()[name] || []) {
      if (net.family === 'IPv4' && !net.internal && net.mac && net.mac !== '00:00:00:00:00:00')
        return net.mac.toUpperCase();
    }
  }
  return '02:00:00:00:00:01';
}
function __winAirPlaySessionUuid() {
  return require('crypto').randomUUID();
}
function __winAirPlayPairingPath(host, port) {
  const path = require('path');
  const base = process.env.WIN2AP_PAIRING_DIR
    || path.join(process.env.LOCALAPPDATA || process.env.APPDATA || '.', 'win2ap', 'pairings');
  const safe = String(host + '_' + port).replace(/[^a-zA-Z0-9._-]/g, '_');
  return path.join(base, safe + '.json');
}
function __winAirPlayLoadPairing(host, port) {
  const fs = require('fs');
  try {
    const p = __winAirPlayPairingPath(host, port);
    if (!fs.existsSync(p)) return null;
    return JSON.parse(fs.readFileSync(p, 'utf8'));
  } catch { return null; }
}
function __winAirPlaySavePairing(host, port, data) {
  const fs = require('fs');
  const path = require('path');
  try {
    const p = __winAirPlayPairingPath(host, port);
    fs.mkdirSync(path.dirname(p), { recursive: true });
    const existing = __winAirPlayLoadPairing(host, port) || {};
    const merged = Object.assign(existing, data);
    for (const k of Object.keys(merged)) if (merged[k] == null) delete merged[k];
    fs.writeFileSync(p, JSON.stringify(merged, null, 2));
  } catch { /* best effort */ }
}
function __winAirPlayApplyPairing(client, saved) {
  if (!saved) return false;
  let applied = false;
  if (saved.auth_secret) { client.authSecret = saved.auth_secret; applied = true; }
  if (saved.pairing_id) client.pairingId = saved.pairing_id;
  if (saved.credentials) {
    try {
      client.credentials = Credentials.parse(saved.credentials);
      applied = true;
    } catch { /* ignore corrupt store */ }
  }
  if (saved.seed) client.seed = Buffer.from(saved.seed, 'hex');
  if (saved.private_key) client.privateKey = Buffer.from(saved.private_key, 'hex');
  return applied;
}
function __win2apOnTvEvent(kind) {
  try {
    const cb = global.__win2apTvEventCallback;
    if (typeof cb === 'function') cb(kind);
  } catch { /* ignore */ }
}
function __win2apHealthStderr(episode, detail) {
  try {
    process.stderr.write('[health] episode=' + episode + ' detail=' + detail + '\\n');
  } catch { /* ignore */ }
}
function __win2apResetRtspEndAttempts(client) {
  if (client) client.__win2apEndAttempts = 0;
}
`;

// 262144 = 0x40000 = ALAC/44100/16/2 in the AirPlay 2 format bitmask (NOT raw PCM).
const ALAC_FORMAT = 'audioFormat: 262144, // ALAC 44100/16/2 (0x40000 — win2ap)';
const LATENCY_LINE = 'audioLatency: Number(process.env.WIN2AP_LATENCY_FRAMES || 4410), // win2ap (~100ms)';
const LATENCY_MIN_LINE = 'latencyMin: Number(process.env.WIN2AP_LATENCY_FRAMES || 4410), // win2ap';

for (const file of rtspTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  const migrated = src
    .replace(/WIN_AIRPLAY_PAIRING_DIR/g, 'WIN2AP_PAIRING_DIR')
    .replace(/WIN_AIRPLAY_LATENCY_FRAMES/g, 'WIN2AP_LATENCY_FRAMES')
    .replace(/'WinAirPlay', 'pairings'/g, "'win2ap', 'pairings'")
    .replace(/win-airplay/g, 'win2ap');
  if (migrated !== src) {
    src = migrated;
    changed = true;
  }

  if (!src.includes('__winAirPlayLocalMac')) {
    const marker = 'Object.defineProperty(exports, "__esModule", { value: true });';
    if (!src.includes(marker)) {
      console.warn('patch-airplay-lib: unexpected rtsp format, skip', file);
      continue;
    }
    src = src.replace(marker, marker + helper);
    src = src.replace(
      /deviceID: '2C:61:F3:B6:64:C1',\s*sessionUUID: '8EB266BA-B741-40C5-8213-4B7A38DF8773',/,
      'deviceID: __winAirPlayLocalMac(),\n                sessionUUID: __winAirPlaySessionUuid(),',
    );
    changed = true;
  } else if (!src.includes('function __winAirPlayLoadPairing')) {
    const anchor = 'function __winAirPlaySessionUuid() {\n  return require(\'crypto\').randomUUID();\n}\n';
    const pairingHelper = `
function __winAirPlayPairingPath(host, port) {
  const path = require('path');
  const base = process.env.WIN2AP_PAIRING_DIR
    || path.join(process.env.LOCALAPPDATA || process.env.APPDATA || '.', 'win2ap', 'pairings');
  const safe = String(host + '_' + port).replace(/[^a-zA-Z0-9._-]/g, '_');
  return path.join(base, safe + '.json');
}
function __winAirPlayLoadPairing(host, port) {
  const fs = require('fs');
  try {
    const p = __winAirPlayPairingPath(host, port);
    if (!fs.existsSync(p)) return null;
    return JSON.parse(fs.readFileSync(p, 'utf8'));
  } catch { return null; }
}
function __winAirPlaySavePairing(host, port, data) {
  const fs = require('fs');
  const path = require('path');
  try {
    const p = __winAirPlayPairingPath(host, port);
    fs.mkdirSync(path.dirname(p), { recursive: true });
    const existing = __winAirPlayLoadPairing(host, port) || {};
    const merged = Object.assign(existing, data);
    for (const k of Object.keys(merged)) if (merged[k] == null) delete merged[k];
    fs.writeFileSync(p, JSON.stringify(merged, null, 2));
  } catch { /* best effort */ }
}
function __winAirPlayApplyPairing(client, saved) {
  if (!saved) return false;
  let applied = false;
  if (saved.auth_secret) { client.authSecret = saved.auth_secret; applied = true; }
  if (saved.pairing_id) client.pairingId = saved.pairing_id;
  if (saved.credentials) {
    try {
      client.credentials = Credentials.parse(saved.credentials);
      applied = true;
    } catch { /* ignore corrupt store */ }
  }
  if (saved.seed) client.seed = Buffer.from(saved.seed, 'hex');
  if (saved.private_key) client.privateKey = Buffer.from(saved.private_key, 'hex');
  return applied;
}`;
    if (src.includes(anchor)) {
      src = src.replace(anchor, anchor + pairingHelper);
      changed = true;
    }
  }

  if (src.includes('audioFormat: 4194304')) {
    src = src.replace(/audioFormat: 4194304,[^\n]*/g, ALAC_FORMAT);
    changed = true;
  } else if (src.match(/audioFormat: 262144, \/\/ PCM/)) {
    src = src.replace(/audioFormat: 262144, \/\/ PCM[^\n]*/g, ALAC_FORMAT);
    changed = true;
  }

  const beforeLatency = src;
  src = src.replace(/audioLatency: Number\(process\.env\.WIN(?:AIRPLAY|2AP)_LATENCY_FRAMES \|\| \d+\)[^\n]*/g, LATENCY_LINE);
  src = src.replace(/audioLatency: \d+,[^\n]*/g, LATENCY_LINE);
  if (src !== beforeLatency) changed = true;

  const beforeMin = src;
  src = src.replace(/latencyMin: Number\(process\.env\.WIN(?:AIRPLAY|2AP)_LATENCY_FRAMES \|\| \d+\)[^\n]*/g, LATENCY_MIN_LINE);
  src = src.replace(/latencyMin: \d+,[^\n]*/g, LATENCY_MIN_LINE);
  if (src !== beforeMin) changed = true;

  // Remember receiver port for pairing file names.
  const portNeedle = 'Client.prototype.startHandshake = function (udpServers, host, port) {\n    this.startTimeout();\n    this.hostip = host;';
  const portFix = 'Client.prototype.startHandshake = function (udpServers, host, port) {\n    this.startTimeout();\n    this.hostip = host;\n    this.port = port;';
  if (src.includes(portNeedle) && !src.includes('this.port = port;')) {
    src = src.replace(portNeedle, portFix);
    changed = true;
  }

  // Reuse saved pairing — skip PIN on reconnect.
  const connectNeedle = `            if (this.needPassword || this.needPin) {
                this.status = PAIR_PIN_START;
                this.sendNextRequest();
                this.startHeartBeat();`;
  const connectFix = `            if (this.needPassword || this.needPin) {
                const saved = __winAirPlayLoadPairing(host, port);
                if (saved?.credentials && __winAirPlayApplyPairing(this, saved)) {
                    this.logLine?.('Using saved pairing for ' + host + ':' + port);
                    this.status = PAIR_VERIFY_HAP_1;
                } else if (saved?.auth_secret && __winAirPlayApplyPairing(this, saved)) {
                    this.logLine?.('Using saved auth for ' + host + ':' + port);
                    this.status = PAIR_VERIFY_1;
                } else {
                    this.status = PAIR_PIN_START;
                }
                this.sendNextRequest();
                this.startHeartBeat();`;
  if (src.includes(connectNeedle) && !src.includes('Using saved pairing')) {
    src = src.replace(connectNeedle, connectFix);
    changed = true;
  }

  const pinStartNeedle = `        case PAIR_PIN_START:
            if (!this.transient) {
                this.emit('need_password');
            }`;
  const pinStartFix = `        case PAIR_PIN_START:
            if (!this.transient && !this.credentials) {
                this.emit('need_password');
            }`;
  if (src.includes(pinStartNeedle) && !src.includes('!this.credentials')) {
    src = src.replace(pinStartNeedle, pinStartFix);
    changed = true;
  }

  const authSaveNeedle = `        case PAIR_PIN_SETUP_3:
            this.status = PAIR_VERIFY_1;
            this.authSecret = this.a;
            break;`;
  const authSaveFix = `        case PAIR_PIN_SETUP_3:
            this.status = PAIR_VERIFY_1;
            this.authSecret = this.a;
            __winAirPlaySavePairing(this.hostip, this.port, { auth_secret: this.a });
            break;`;
  if (src.includes(authSaveNeedle) && !src.includes('__winAirPlaySavePairing')) {
    src = src.replace(authSaveNeedle, authSaveFix);
    changed = true;
  }

  const hapSaveNeedle = `            this.encryptedChannel = true;
            this.status = SETUP_AP2_1;
            break;
        case SETUP_AP2_1:`;
  const hapSaveFix = `            this.encryptedChannel = true;
            this.status = SETUP_AP2_1;
            __winAirPlaySavePairing(this.hostip, this.port, {
                auth_secret: this.authSecret,
                pairing_id: this.pairingId,
                credentials: this.credentials ? this.credentials.toString() : null,
                seed: this.seed ? this.seed.toString('hex') : null,
                private_key: this.privateKey ? Buffer.from(this.privateKey).toString('hex') : null,
            });
            break;
        case SETUP_AP2_1:`;
  if (src.includes(hapSaveNeedle) && !src.includes('private_key: this.privateKey')) {
    src = src.replace(hapSaveNeedle, hapSaveFix);
    changed = true;
  }

  // Saved-pairing reconnect skips pair-setup, so this.srp is the constructor SRP
  // helper and has no computeK(). Event keys then come from pair-verify.
  const recordNeedle = `                this.event_credentials = new Credentials("sdsds", "", "", "", this.seed);
                this.event_credentials.writeKey = enc.HKDF("sha512", Buffer.from("Events-Salt"), this.srp.computeK(), Buffer.from("Events-Read-Encryption-Key"), 32);
                this.event_credentials.readKey = enc.HKDF("sha512", Buffer.from("Events-Salt"), this.srp.computeK(), Buffer.from("Events-Write-Encryption-Key"), 32);`;
  const recordFix = `                this.event_credentials = new Credentials("sdsds", "", "", "", this.seed);
                const eventSecret = (typeof this.srp?.computeK === "function")
                    ? this.srp.computeK()
                    : (this.sharedSecret || this.verifier_hap_1?.sharedSecret); // win2ap reconnect
                if (!eventSecret)
                    throw new Error("AirPlay event channel secret missing after pairing");
                this.event_credentials.writeKey = enc.HKDF("sha512", Buffer.from("Events-Salt"), eventSecret, Buffer.from("Events-Read-Encryption-Key"), 32);
                this.event_credentials.readKey = enc.HKDF("sha512", Buffer.from("Events-Salt"), eventSecret, Buffer.from("Events-Write-Encryption-Key"), 32);`;
  if (src.includes(recordNeedle)) {
    src = src.replace(recordNeedle, recordFix);
    changed = true;
  }

  const cleanupNeedle = 'Client.prototype.cleanup = function (type, msg) {\n    this.emit(\'end\', type, msg);';
  const cleanupFix = 'Client.prototype.cleanup = function (type, msg) {\n    if (this.__win2apCleaningUp)\n        return;\n    this.__win2apCleaningUp = true;\n    this.emit(\'end\', type, msg);';
  if (src.includes(cleanupNeedle) && !src.includes('__win2apCleaningUp')) {
    src = src.replace(cleanupNeedle, cleanupFix);
    changed = true;
  }

  const socketEndNeedle = `        this.socket.on('end', () => {
            if (this.debug)
                this.logLine?.('block2');
            this.cleanup('disconnected');
        });`;
  const socketEndFix = `        this.socket.on('end', () => {
            if (this.__win2apCleaningUp)
                return;
            if (this.debug)
                this.logLine?.('block2');
            this.socket = null;
            this.clearTimeout();
            if (this.session) {
                const nextAttempt = (this.__win2apEndAttempts ?? 0) + 1;
                this.__win2apEndAttempts = nextAttempt;
                if (nextAttempt <= config.rtsp_retry_attempts) {
                    const baseBackOff = Math.min(config.rtsp_retry_base_ms * Math.pow(2, nextAttempt - 1), config.rtsp_retry_max_ms);
                    const jitter = Math.random() * config.rtsp_retry_jitter_ms;
                    const backOff = baseBackOff + jitter;
                    __win2apHealthStderr('rtsp_retry', 'end attempt=' + nextAttempt);
                    setTimeout(() => {
                        if (!this.__win2apCleaningUp) {
                            this.startTimeout();
                            connect();
                        }
                    }, backOff);
                    return;
                }
            }
            this.cleanup('disconnected');
        });`;
  if (src.includes(socketEndNeedle) && !src.includes("__win2apHealthStderr('rtsp_retry'")) {
    src = src.replace(socketEndNeedle, socketEndFix);
    changed = true;
  }

  const eventSocketNeedle = `                this.eventsocket.on('data', (data) => {
                    if (this.debug) {
                        this.logLine?.('eventsocket.data', data);
                        try {
                            const decrypted = this.event_credentials?.decrypt(data);
                            if (decrypted) {
                                this.logLine?.('eventsocket.data2', decrypted.toString());
                            }
                        }
                        catch (err) {
                            this.logLine?.('eventsocket.decrypt.error', err);
                        }
                    }
                });`;
  const eventSocketFix = `                this.eventsocket.on('data', (data) => {
                    if (this.debug)
                        this.logLine?.('eventsocket.data', data);
                    try {
                        const decrypted = this.event_credentials?.decrypt(data);
                        if (!decrypted)
                            return;
                        const text = decrypted.toString();
                        if (this.debug)
                            this.logLine?.('eventsocket.data2', text);
                        if (text.includes('sendMediaRemoteCommandTpaus')) {
                            __win2apHealthStderr('tv_pause', 'receiver_media_remote');
                            __win2apOnTvEvent('pause');
                        }
                        else if (text.includes('sendMediaRemoteCommandTpbpr') || text.includes('sendMediaRemoteCommandTplay')) {
                            __win2apHealthStderr('tv_play', 'receiver_media_remote');
                            __win2apOnTvEvent('play');
                        }
                    }
                    catch (err) {
                        if (this.debug)
                            this.logLine?.('eventsocket.decrypt.error', err);
                    }
                });`;
  if (src.includes(eventSocketNeedle) && !src.includes('episode=tv_pause')) {
    src = src.replace(eventSocketNeedle, eventSocketFix);
    changed = true;
  }

  const playingResetNeedle = `    try {
        if (this.callback != null) {
            this.callback();
        }
    }`;
  const playingResetFix = `    if (this.status === PLAYING)
        __win2apResetRtspEndAttempts(this);
    try {
        if (this.callback != null) {
            this.callback();
        }
    }`;
  if (src.includes(playingResetNeedle) && !src.includes('__win2apResetRtspEndAttempts')) {
    src = src.replace(playingResetNeedle, playingResetFix);
    changed = true;
  }

  if (changed) {
    fs.writeFileSync(file, src);
    console.log('patch-airplay-lib: patched rtsp', file);
  }
}

const alacBugNeedle = '(alacEncoding || credentials)';
const alacBugFix = 'alacEncoding';

for (const file of airtunesTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  const migrated = src
    .replace(/WIN_AIRPLAY_LATENCY_FRAMES/g, 'WIN2AP_LATENCY_FRAMES')
    .replace(/win-airplay/g, 'win2ap');
  if (migrated !== src) {
    src = migrated;
    changed = true;
  }

  if (src.includes(alacBugNeedle)) {
    src = src.replace(alacBugNeedle, alacBugFix + ' // win2ap');
    changed = true;
  }

  // Clock sync happens when the first PCM frame is written, not during pairing.
  if (src.includes('this.audioOut?.resyncClock?.(this.audioLatency)')) {
    src = src.replace(
      /\s*try \{ this\.audioOut\?\.resyncClock\?\.\(this\.audioLatency\); \} catch \(_\) \{\}\n/,
      '\n',
    );
    changed = true;
  }

  if (changed) {
    fs.writeFileSync(file, src);
    console.log('patch-airplay-lib: patched airtunes', file);
  }
}

const cbufHelper = `
function __win2apLowLatencyCbuf() {
    const preset = String(process.env.WIN2AP_STREAMING_PRESET || 'balanced').toLowerCase();
    if (process.env.WIN2AP_LOW_LATENCY_CBUF === '1')
        return true;
    return preset === 'fidelity';
}
`;

const cbufFillBlock = `        const __win2apFillAt = __win2apLowLatencyCbuf()
            ? this.packetSize * 2
            : Math.max(this.packetSize * 4, this.maxSize / 2); // win2ap stability
        if (this.status === FILLING && this.currentSize >= __win2apFillAt) {`;

const cbufDrainBlock = `            const __win2apDrainBelow = __win2apLowLatencyCbuf()
                ? this.packetSize * 4
                : this.maxSize / 2; // win2ap stability
            if (this.status === DRAINING && this.currentSize < __win2apDrainBelow) {`;

for (const file of circularTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  const migrated = src.replace(/win-airplay/g, 'win2ap');
  if (migrated !== src) {
    src = migrated;
    changed = true;
  }

  if (!src.includes('function __win2apLowLatencyCbuf')) {
    const marker = 'Object.defineProperty(exports, "__esModule", { value: true });';
    if (src.includes(marker)) {
      src = src.replace(marker, marker + cbufHelper);
      changed = true;
    }
  }

  const fillPatterns = [
    'if (this.status === FILLING && this.currentSize > this.maxSize / 2) {',
    'if (this.status === FILLING && this.currentSize >= this.packetSize * 2) { // win2ap low-latency',
    /if \(this\.status === FILLING && this\.currentSize >= __win2apFillAt\) \{[\s\S]*?\/\/ win2ap stability\n        if \(this\.status === FILLING && this\.currentSize >= __win2apFillAt\) \{/,
  ];
  if (src.includes('__win2apFillAt')) {
    // already patched with stability block — skip duplicate
  } else if (src.includes(fillPatterns[0])) {
    src = src.replace(fillPatterns[0], cbufFillBlock);
    changed = true;
  } else if (src.includes(fillPatterns[1])) {
    src = src.replace(fillPatterns[1], cbufFillBlock);
    changed = true;
  }

  const drainPatterns = [
    'if (this.status === DRAINING && this.currentSize < this.maxSize / 2) {',
    'if (this.status === DRAINING && this.currentSize < this.packetSize * 4) { // win2ap low-latency',
  ];
  if (!src.includes('__win2apDrainBelow')) {
    if (src.includes(drainPatterns[0])) {
      src = src.replace(drainPatterns[0], cbufDrainBlock);
      changed = true;
    } else if (src.includes(drainPatterns[1])) {
      src = src.replace(drainPatterns[1], cbufDrainBlock);
      changed = true;
    }
  }

  if (changed) {
    fs.writeFileSync(file, src);
    console.log('patch-airplay-lib: patched circularBuffer', file);
  }
}

const audioOutTargets = [
  path.join(distRoot, 'core', 'audioOut.js'),
  path.join(distRoot, 'esm', 'core', 'audioOut.js'),
];

const resyncMethod = `
    /** win2ap: anchor RTP clock when the first PCM frame is sent. */
    resyncClock(extraLatencyFrames) {
        const frames = Number(extraLatencyFrames ?? this.latencyFrames ?? process.env.WIN2AP_LATENCY_FRAMES ?? 4410);
        if (Number.isFinite(frames) && frames > 0) {
            this.latencyFrames = frames;
        }
        const latencyMs = (this.latencyFrames / config_1.default.sampling_rate) * 1000;
        this.rtpTimeRef = Date.now() - latencyMs;
        this.lastSeq = -1;
    }`;

const udpServersTargets = [
  path.join(distRoot, 'core', 'udpServers.js'),
  path.join(distRoot, 'esm', 'core', 'udpServers.js'),
];

const controlSyncNeedle = `        packet.writeUInt32BE((0, numUtil_1.low32)(seq * config_1.default.frames_per_packet), 4);
        const ntpTime = ntp_1.default.timestamp();
        ntpTime.copy(packet, 8);
        packet.writeUInt32BE((0, numUtil_1.low32)(seq * config_1.default.frames_per_packet + config_1.default.sampling_rate * 2), 16);`;

const controlSyncFix = `        const nowRtp = (0, numUtil_1.low32)(seq * config_1.default.frames_per_packet + config_1.default.sampling_rate * 2);
        const latency = Number(process.env.WIN2AP_LATENCY_FRAMES || dev?.audioLatency || 4410);
        const playRtp = (0, numUtil_1.low32)(nowRtp - latency);
        packet.writeUInt32BE(playRtp, 4); // win2ap: play point = nowRtp - latency (was ~2s off)
        const ntpTime = ntp_1.default.timestamp();
        ntpTime.copy(packet, 8);
        packet.writeUInt32BE(nowRtp, 16);`;

for (const file of udpServersTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  const migrated = src
    .replace(/WIN_AIRPLAY_LATENCY_FRAMES/g, 'WIN2AP_LATENCY_FRAMES')
    .replace(/win-airplay/g, 'win2ap');
  if (migrated !== src) {
    src = migrated;
    changed = true;
  }

  if (src.includes('win2ap: play point') || src.includes('win-airplay: play point')) {
    if (changed) {
      fs.writeFileSync(file, src);
      console.log('patch-airplay-lib: migrated udpServers', file);
    }
    continue;
  }
  if (!src.includes(controlSyncNeedle)) {
    console.warn('patch-airplay-lib: unexpected udpServers format, skip', file);
    continue;
  }
  src = src.replace(controlSyncNeedle, controlSyncFix);
  fs.writeFileSync(file, src);
  console.log('patch-airplay-lib: patched udpServers', file);
}

for (const file of audioOutTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  const migrated = src
    .replace(/WIN_AIRPLAY_LATENCY_FRAMES/g, 'WIN2AP_LATENCY_FRAMES')
    .replace(/win-airplay/g, 'win2ap');
  if (migrated !== src) {
    src = migrated;
    changed = true;
  }

  if (src.includes('win2ap: anchor RTP clock') || src.includes('win-airplay: anchor RTP clock')) {
    src = src.replace(
      /\/\*\* win(?:-airplay|2ap): anchor RTP clock[\s\S]*?this\.lastSeq = -1;\s*\}/,
      resyncMethod.trim(),
    );
    changed = true;
  } else if (!src.includes('resyncClock')) {
    src = src.replace(
      '        this.latencyApplied = true;\n    }\n}\nexports.default = AudioOut;',
      `        this.latencyApplied = true;\n    }${resyncMethod}\n}\nexports.default = AudioOut;`,
    );
    changed = true;
  }

  if (changed) {
    fs.writeFileSync(file, src);
    console.log('patch-airplay-lib: patched audioOut', file);
  }
}
