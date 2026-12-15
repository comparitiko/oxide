import assert from 'node:assert/strict'
import {setTimeout as wait} from 'node:timers/promises'
import {SaveChecks,combine,emptyCheck,visibleCheck,issuePath} from '../src/checks.ts'

const path='hello/src/main.rs'
let report,stops=0
const calls=[]
const checks=new SaveChecks(value=>report=value,
  (file,token,trusted)=>new Promise(resolve=>calls.push({file,token,trusted,resolve})),
  ()=>stops++)
checks.schedule('notes.txt',false,0)
checks.schedule('hello/Cargo.toml',false,0)
checks.schedule(path,true,0)
await wait(5)
assert.equal(calls.length,1)
assert.equal(calls[0].file,path)
assert.equal(calls[0].trusted,true)
assert.ok(report.running)
checks.schedule(path,false,0)
assert.equal(stops,1)
await wait(5)
calls[1].resolve({root:'hello',issues:[]})
calls[0].resolve({failure:'stale',issues:[]})
await wait(0)
assert.deepEqual(report,{root:'hello',file:path,issues:[]})
assert.equal(visibleCheck(report,'hello/src/lib.rs'),report)
assert.equal(visibleCheck(report,'hello2/src/lib.rs'),emptyCheck)

const issue={level:'error',code:'E0384',summary:'immutable',span:{file_name:'src/main.rs',line_start:2,column_start:1}}
const other={...issue,span:{...issue.span,file_name:'src/lib.rs'}}
assert.equal(issuePath(report,other),'hello/src/lib.rs')
assert.equal(issuePath(report,{span:{file_name:'../outside'}}),'')
report.issues=[issue,issue,other]
const result=combine(report,path,'fn main(){\nx = 2;\n}',[
  {from:11,source:'E0384',severity:'error',message:'immutable'},
  {from:0,severity:'warning',message:'unused'}
])
assert.deepEqual(result.local,[issue])
assert.equal(result.errors,2)
assert.equal(result.warnings,1)
assert.equal(result.count,3)
checks.clear()
assert.equal(report,emptyCheck)
console.log('Save scheduling, cancellation, diagnostic merging and file paths passed')
