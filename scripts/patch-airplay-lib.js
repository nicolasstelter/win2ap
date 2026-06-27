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
`;

// 262144 = 0x40000 = ALAC/44100/16/2 in the AirPlay 2 format bitmask (NOT raw PCM).
const ALAC_FORMAT = 'audioFormat: 262144, // ALAC 44100/16/2 (0x40000 — win-airplay)';
const LATENCY_LINE = 'audioLatency: Number(process.env.WIN_AIRPLAY_LATENCY_FRAMES || 4410), // win-airplay (~100ms)';
const LATENCY_MIN_LINE = 'latencyMin: Number(process.env.WIN_AIRPLAY_LATENCY_FRAMES || 4410), // win-airplay';

for (const file of rtspTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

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
  }

  if (src.includes('audioFormat: 4194304')) {
    src = src.replace(/audioFormat: 4194304,[^\n]*/g, ALAC_FORMAT);
    changed = true;
  } else if (src.match(/audioFormat: 262144, \/\/ PCM/)) {
    src = src.replace(/audioFormat: 262144, \/\/ PCM[^\n]*/g, ALAC_FORMAT);
    changed = true;
  }

  const beforeLatency = src;
  src = src.replace(/audioLatency: Number\(process\.env\.WIN_AIRPLAY_LATENCY_FRAMES \|\| \d+\)[^\n]*/g, LATENCY_LINE);
  src = src.replace(/audioLatency: \d+,[^\n]*/g, LATENCY_LINE);
  if (src !== beforeLatency) changed = true;

  const beforeMin = src;
  src = src.replace(/latencyMin: Number\(process\.env\.WIN_AIRPLAY_LATENCY_FRAMES \|\| \d+\)[^\n]*/g, LATENCY_MIN_LINE);
  src = src.replace(/latencyMin: \d+,[^\n]*/g, LATENCY_MIN_LINE);
  if (src !== beforeMin) changed = true;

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

  if (src.includes(alacBugNeedle)) {
    src = src.replace(alacBugNeedle, alacBugFix + ' // win-airplay');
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

for (const file of circularTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  const playNeedle = 'if (this.status === FILLING && this.currentSize > this.maxSize / 2) {';
  const playLow = 'if (this.status === FILLING && this.currentSize >= this.packetSize * 2) { // win-airplay low-latency';
  if (src.includes(playNeedle)) {
    src = src.replace(playNeedle, playLow);
    changed = true;
  }

  const drainNeedle = 'if (this.status === DRAINING && this.currentSize < this.maxSize / 2) {';
  const drainLow = 'if (this.status === DRAINING && this.currentSize < this.packetSize * 4) { // win-airplay low-latency';
  if (src.includes(drainNeedle)) {
    src = src.replace(drainNeedle, drainLow);
    changed = true;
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
    /** win-airplay: anchor RTP clock when the first PCM frame is sent. */
    resyncClock(_extraLatencyFrames) {
        this.rtpTimeRef = Date.now();
        this.lastSeq = -1;
    }`;

for (const file of audioOutTargets) {
  if (!fs.existsSync(file)) continue;
  let src = fs.readFileSync(file, 'utf8');
  let changed = false;

  if (src.includes('win-airplay: anchor RTP clock')) {
    src = src.replace(
      /\/\*\* win-airplay: anchor RTP clock[\s\S]*?this\.lastSeq = -1;\s*\}/,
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
