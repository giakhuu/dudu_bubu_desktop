const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const { version, productName } = require('../package.json');
const distDir = path.join(__dirname, '..', 'dist');
const targetDir = path.resolve(process.argv[2] || path.join(__dirname, '..', '..', 'server', 'updates'));
const artifacts = {
  darwin: `${productName}-${version}-universal-mac.zip`,
  win32: `${productName} Setup ${version}.exe`
};

function sha512(file) {
  return crypto.createHash('sha512').update(fs.readFileSync(file)).digest('base64');
}

fs.mkdirSync(targetDir, { recursive: true });
const files = {};
for (const [platform, name] of Object.entries(artifacts)) {
  const source = path.join(distDir, name);
  if (!fs.existsSync(source)) {
    console.warn(`Skip ${platform}: ${name} not found in dist/`);
    continue;
  }
  fs.copyFileSync(source, path.join(targetDir, name));
  files[platform] = { name, sha512: sha512(source) };
  console.log(`Published ${name}`);
}
if (!Object.keys(files).length) {
  console.error('Nothing to publish. Run the build first.');
  process.exit(1);
}
fs.writeFileSync(path.join(targetDir, 'latest.json'), JSON.stringify({ version, files }, null, 2));
console.log(`latest.json -> ${version} in ${targetDir}`);
