import assert from 'node:assert/strict'
import {selectPaths,topLevel,pasteFolder,remapClip} from '../src/workspace.ts'
const folder=path=>({path,directory:true})
const file=path=>({path,directory:false})
const rows=[folder('src'),folder('src/bin'),file('src/bin/a.rs'),file('src/lib.rs'),file('Cargo.toml')]
const order=rows.map(i=>i.path)
let selection=selectPaths(order,new Set(),'','src',false,false)
selection=selectPaths(order,selection,'src','Cargo.toml',true,false)
assert.deepEqual([...selection],['src','Cargo.toml'])
selection=selectPaths(order,selection,'Cargo.toml','src',true,false)
assert.deepEqual([...selection],['Cargo.toml'])
assert.deepEqual([...selectPaths(order,selection,'src/bin/a.rs','src',false,true)],order.slice(0,3))
assert.deepEqual([...selectPaths(order,selection,'src','src/bin/a.rs',true,true)].sort(),[...order.slice(0,3),'Cargo.toml'].sort())
assert.deepEqual([...selectPaths(order,selection,'hidden','src',false,true)],['src'])
assert.deepEqual([...selectPaths(order,selection,'src','',true,false)],[])
assert.deepEqual(topLevel(rows),[rows[0],rows[4]])
assert.deepEqual(topLevel([file('src/bin/a.rs'),folder('src'),folder('src2')]),[folder('src'),folder('src2')])
const copy={items:topLevel(rows),mode:'copy'}
const cut={...copy,mode:'cut'}
assert.equal(pasteFolder(null,folder('')),null)
assert.equal(pasteFolder(copy,folder('')),'')
assert.equal(pasteFolder(cut,folder('')),null)
assert.equal(pasteFolder(cut,file('tests/main.rs')),'tests')
assert.equal(pasteFolder({mode:'cut',items:[file('a/b'),file('c/d')]},folder('a')),'a')
for(const clip of [copy,cut]){
  assert.equal(pasteFolder(clip,folder('src')),null)
  assert.equal(pasteFolder(clip,folder('src/bin')),null)
  assert.equal(pasteFolder(clip,folder('src2')),'src2')
  assert.deepEqual(remapClip(clip,'src','other').items,[folder('other'),file('Cargo.toml')])
  const remaining=remapClip(clip,'src','')
  assert.deepEqual(remaining.items,[file('Cargo.toml')])
  assert.equal(remapClip(remaining,'Cargo.toml',''),null)
  assert.deepEqual(remapClip(clip,'sr',''),clip)
}
console.log('Group selection, nested entries, clipboard, drag destinations and path changes passed')
