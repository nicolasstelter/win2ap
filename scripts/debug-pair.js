const path = require('path');
const pkgRoot = path.dirname(require.resolve('@lox-audioserver/node-airplay-sender'));
const AirTunes = require(path.join(pkgRoot, 'core', 'index.js')).default;

const txt = [
  'cn=0,1,2,3','da=true','et=0,3,5','ft=0x5A7FDFD5,0x3C175FDE','sf=1604',
  'md=0,1,2','am=AppleTV5,3','pk=6858b8743228661ffbe4d1f116fcb21fb15878c3cae57ebb7ffe25e2ee2a3412',
  'tp=UDP','vn=65537','vs=950.7.1','ov=26.5','vv=1',
];

const airtunes = new AirTunes({ packetSize: 1416 });
airtunes.on('device', (k, s, d) => console.log('device', k, s, d));
airtunes.add('192.168.178.117', { port: 7000, airplay2: true, debug: true, log: (l,m)=>console.log(l,m) }, 2, txt);
setTimeout(() => process.exit(0), 15000);
