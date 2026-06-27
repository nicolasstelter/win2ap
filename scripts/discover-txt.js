const { Bonjour } = require('bonjour-service');
const bonjour = new Bonjour();

const timeout = setTimeout(() => {
  console.log('No _raop._tcp services found in 5s');
  bonjour.destroy();
  process.exit(1);
}, 5000);

const browser = bonjour.find({ type: 'raop' }, (service) => {
  clearTimeout(timeout);
  console.log(JSON.stringify({
    name: service.name,
    host: service.addresses?.find((a) => !a.includes(':')) || service.host,
    port: service.port,
    txt: Object.entries(service.txt || {}).map(([k, v]) => `${k}=${v}`),
    rawTxt: service.txt,
  }, null, 2));
  bonjour.destroy();
  process.exit(0);
});
