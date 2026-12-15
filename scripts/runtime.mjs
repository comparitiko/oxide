// Build Lima in the project cache. No brew, global Go installation or sudo.
import {createHash} from 'node:crypto'
import {execFileSync} from 'node:child_process'
import {chmodSync,copyFileSync,createReadStream,existsSync,mkdirSync,readFileSync,readdirSync,renameSync,writeFileSync} from 'node:fs'
import {join,relative} from 'node:path'
import {fileURLToPath} from 'node:url'

if(process.platform!=='darwin'||process.arch!=='arm64')throw Error('Oxide requires Apple Silicon macOS')
const target=fileURLToPath(new URL('../src-tauri/target/',import.meta.url))
const cache=join(target,'vm-downloads'), dest=join(target,'oxide-runtime')
const version='2.3.1', go='go1.26.12.darwin-arm64.tar.gz'
const work=join(target,'vm-build-'+version),source=join(work,'lima-'+version)
const image='debian-13-genericcloud-arm64-20261130-2678.qcow2'
const digest=readFileSync(new URL('../src-tauri/src/linux.yaml',import.meta.url),'utf8').match(/sha512:([a-f0-9]{128})/)[1]
const exe=join(dest,'bin/limactl')
const run=(bin,args,options={})=>execFileSync(bin,args,{stdio:'inherit',...options})
const read=path=>readFileSync(path,'utf8')
for(const dir of [cache,work,join(dest,'bin'),join(dest,'share/lima/templates'),join(dest,'licenses')])mkdirSync(dir,{recursive:true})

async function sha(file,hash){
  const h=createHash(hash.length===128?'sha512':'sha256')
  for await(const chunk of createReadStream(file))h.update(chunk)
  return h.digest('hex')
}
async function download(name,url,hash){
  const file=join(cache,name)
  if(existsSync(file)&&await sha(file,hash)===hash)return file
  console.log('Fetching',name)
  const tmp=file+'.partial'
  run('/usr/bin/curl',['--proto','=https','--proto-redir','=https','-fsSL','--retry','3','-o',tmp,url])
  if(await sha(tmp,hash)!==hash)throw Error('Checksum mismatch for '+name)
  renameSync(tmp,file)
  return file
}

const stamp=join(work,'runtime.sha256')
const fingerprint=async()=>[await sha(fileURLToPath(import.meta.url),''),await sha(exe,'')].join(':')
if(!existsSync(exe)||!existsSync(stamp)||read(stamp)!==await fingerprint()){
  const repo='https://github.com/lima-vm/lima'
  const src=await download('lima-'+version+'.tar.gz',repo+'/archive/refs/tags/v'+version+'.tar.gz',
    '5749c82356f6e6daedd1490b56ec74351df724789ba81c80eaee5b2e0e96bb99')
  const vendor='lima-'+version+'-go-mod-vendor.tar.gz'
  const deps=await download(vendor,repo+'/releases/download/v'+version+'/'+vendor,
    'a4ea06636a4638274cd99356ab076117d460e9002e5e57fc9e35c1cbbe88ad9a')
  const sdk=await download(go,'https://go.dev/dl/'+go,
    '8b4ad658d0e26c675a8ea1577dd19720e0abaa71d1b74745fb780e271889674d')
  console.log('Building Lima '+version+' for macOS 13+')
  run('/usr/bin/tar',['xzf',src,'-C',work])
  run('/usr/bin/tar',['xzf',deps,'-C',source,'vendor'])
  run('/usr/bin/tar',['xzf',sdk,'-C',work])
  run(join(work,'go/bin/go'),['build','-trimpath','-buildvcs=false','-mod=vendor','-ldflags',
    '-s -w -X github.com/lima-vm/lima/v2/pkg/version.Version='+version,'-o',exe,'./cmd/limactl'],
    {cwd:source,env:{PATH:'/usr/bin:/bin:/usr/sbin:/sbin',HOME:process.env.HOME,TMPDIR:work,GOENV:'off',GOTOOLCHAIN:'local',
      GOPROXY:'off',GOCACHE:join(work,'gocache'),GOPATH:join(work,'gopath'),CGO_ENABLED:'1',MACOSX_DEPLOYMENT_TARGET:'13.0'}})
  run('/usr/bin/codesign',['-f','--entitlements',join(source,'vz.entitlements'),'-s','-',exe])
  chmodSync(exe,0o755)
  copyFileSync(join(source,'templates/default.yaml'),join(dest,'share/lima/templates/default.yaml'))
  for(const name of ['LICENSE','NOTICE'])copyFileSync(join(source,name),join(dest,'licenses','Lima-'+name+'.txt'))
  const notices=[read(join(work,'go/LICENSE'))]
  for(const name of readdirSync(join(source,'vendor'),{recursive:true}).sort()){
    if(!/(^|\/)(license|notice|copying)(\.[a-z]+)?$/i.test(name))continue
    const path=join(source,'vendor',name)
    notices.push(relative(source,path)+'\n'+read(path))
  }
  writeFileSync(join(dest,'licenses/Go-and-dependencies.txt'),notices.join('\n\n'))
  writeFileSync(stamp,await fingerprint())
}
const disk=join(dest,'debian.qcow2')
const url='https://cloud.debian.org/images/cloud/trixie/20261130-2678/'+image
if(!existsSync(disk)||await sha(disk,digest)!==digest){
  copyFileSync(await download(image,url,digest),disk)
}
writeFileSync(join(dest,'licenses/Debian.txt'),[
  'Unmodified Debian 13 ARM64 genericcloud image',url,'SHA512 '+digest,
  'Package copyrights and licenses are in /usr/share/doc/*/copyright in Debian.',
  'Source packages: https://snapshot.debian.org/ and https://deb.debian.org/debian/',
  'Lima source: https://github.com/lima-vm/lima/tree/v'+version,
].join('\n')+'\n')
run('/usr/bin/codesign',['--verify','--strict',exe])
run(exe,['--version'])

// These are data on macOS. Only the Linux guest unpacks and runs the analyzer.
const ra='2026-12-14'
const sources='rust-src-1.100.1.tar.xz'
const analyzerAssets=[
  ['rust-analyzer-'+ra+'.gz','https://github.com/rust-lang/rust-analyzer/releases/download/'+ra+'/rust-analyzer-aarch64-unknown-linux-gnu.gz',
    'f09f3e77c07f928b9dc8d56589fb33104f8fe0a4c2a7ea8cf3984d33f3f34058','rust-analyzer.gz'],
  [sources,'https://static.rust-lang.org/dist/2026-11-27/'+sources,
    '7fa2b6310c255785f6567c5745b38a7c75070703f777d0c8c53a867019b31128','rust-src.tar.xz'],
  ['rust-analyzer-MIT','https://raw.githubusercontent.com/rust-lang/rust-analyzer/'+ra+'/LICENSE-MIT',
    '23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3','licenses/rust-analyzer-MIT.txt']
]
for(const [name,url,hash,asset] of analyzerAssets){
  const file=join(dest,asset)
  if(!existsSync(file)||await sha(file,hash)!==hash)copyFileSync(await download(name,url,hash),file)
}
