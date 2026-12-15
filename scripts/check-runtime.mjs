// Verify the actual packaged helper, then exercise it in a disposable Lima home.
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {createReadStream,readFileSync,realpathSync} from 'node:fs'
import {join} from 'node:path'
import {strict as assert} from 'node:assert'

const bundle=realpathSync(process.argv[2]||'src-tauri/target/release/bundle/macos/Oxide.app')
const runtime=join(bundle,'Contents/Resources/runtime')
const lima=join(runtime,'bin/limactl')
const run=(bin,args)=>execFileSync(bin,args,{encoding:'utf8',env:{HOME:process.env.HOME,PATH:'/usr/bin:/bin:/usr/sbin:/sbin'}})
run('/usr/bin/codesign',['--verify','--deep','--strict',bundle])
run('/usr/bin/codesign',['--verify','--strict',lima])
const entitlements=run('/usr/bin/codesign',['-d','--entitlements','-','--xml',lima])
assert.match(entitlements,/<key>com.apple.security.virtualization<\/key>\s*<true\s*\/>/)
assert.match(run(lima,['--version']),/version 2\.3\.1\b/)
for(const binary of [lima,join(bundle,'Contents/MacOS/oxide')]){
  for(const lib of run('/usr/bin/otool',['-L',binary]).trim().split('\n').slice(1)){
    assert.match(lib.trim(),/^\/(System\/Library|usr\/lib)\//)
  }
  assert.match(run('/usr/bin/otool',['-l',binary]),/minos 13\.0\b/)
}
const disk=createHash('sha512')
for await(const chunk of createReadStream(join(runtime,'debian.qcow2')))disk.update(chunk)
assert.ok(readFileSync('src-tauri/src/linux.yaml','utf8').includes('sha512:'+disk.digest('hex')))
console.log('Verified app signature, Lima, macOS target, system libraries and Debian image.')
execFileSync('cargo',['test','--offline','--locked','--manifest-path','src-tauri/Cargo.toml','--','--include-ignored'],
  {stdio:'inherit',env:{...process.env,OXIDE_TEST_RUNTIME:runtime}})
