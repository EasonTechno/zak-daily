'use strict';
const fs = require('node:fs');
const path = require('node:path');
const version = require('../package.json').version;
const load = name => fs.readFileSync(path.join(__dirname,'..','web',name));
const embed = (name,mime) => 'data:'+mime+';base64,'+load(name).toString('base64');
const html = load('index.html').toString()
  .replace(/<link rel="manifest"[^>]*>/,'')
  .replace('icon-32.png',embed('icon-32.png','image/png'))
  .replaceAll('icon-192.png',embed('icon-192.png','image/png'))
  .replace('<link rel="stylesheet" href="style.css">',()=>'<style>'+load('style.css').toString()
      .replace('valley.svg',embed('valley.svg','image/svg+xml'))+'</style>')
  .replace(/<link rel="stylesheet" href="([a-z]+\.css)">/g,(_tag,name)=>'<style>'+load(name)+'</style>')
  .replace(/<script src="([a-z]+)\.js"><\/script>/g,(_tag,name)=>'<script>'+load(name+'.js')+'</script>');
const dist = path.join(__dirname,'..','dist');
fs.mkdirSync(dist,{recursive:true});
const output = path.join(dist,'Zak-Daily-'+version+'.html');
fs.writeFileSync(output,html);
console.log(output);
