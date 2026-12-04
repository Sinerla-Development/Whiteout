const { execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const MANIFEST = path.join(ROOT, 'bridge', 'Cargo.toml');
const DLL = path.join(ROOT, 'bridge', 'target', 'release', 'winhttp.dll');

if (process.platform !== 'win32') {
  console.log('build-bridge: skipped, the live bridge is only built on Windows');
  process.exit(0);
}

execFileSync('cargo', ['build', '--release', '--manifest-path', MANIFEST], { stdio: 'inherit' });

if (!fs.existsSync(DLL)) {
  console.error('build-bridge: ' + DLL + ' was not built');
  process.exit(1);
}
console.log('build-bridge: ' + DLL + ' (' + fs.statSync(DLL).size + ' bytes)');
