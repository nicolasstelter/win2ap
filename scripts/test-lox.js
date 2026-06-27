const { start } = require('@lox-audioserver/node-airplay-sender');

const host = process.argv[2] || '192.168.178.117';
const port = Number(process.argv[3] || 7000);

console.log(`Testing AirPlay 2 sender to ${host}:${port}…`);

const sender = start(
  {
    host,
    port,
    airplay2: true,
    debug: true,
    log: (level, msg, data) => console.log(`[${level}]`, msg, data ?? ''),
  },
  (event) => console.log('event', event),
);

// 44100 Hz stereo s16le: ~0.1s of silence
const sampleRate = 44100;
const channels = 2;
const bytes = sampleRate * channels * 2 / 10;
const pcm = Buffer.alloc(bytes, 0);

setTimeout(() => {
  console.log('Sending PCM…');
  sender.sendPcm(pcm);
}, 2000);

setTimeout(() => {
  console.log('Stopping…');
  sender.stop();
  process.exit(0);
}, 8000);
