import {readFileSync,existsSync} from 'node:fs'
import assert from 'node:assert/strict'
import {load} from 'cheerio'
import {copyText} from '../src/copy.js'
import {practiceFiles} from '../src/practice.js'

const {pages,projects,license}=JSON.parse(readFileSync('public/book/catalog.json','utf8'))
assert.match(license,/Permission is hereby granted/i)
assert.equal(pages.length,111)
assert.equal(new Set(pages.map(p=>p.id)).size,pages.length)
assert.equal(copyText('$ echo "$HOME"\n/home/oxide\n$ pwd\n/home/oxide','bash'),'echo "$HOME"\npwd')
assert.equal(copyText('echo "$HOME"\n','sh'),'echo "$HOME"\n')
assert.equal(copyText('$ var','rust'),'$ var')
let blocks=0,links=0,transcripts=0
for(const page of pages){
 const $=load(page.html,null,false)
 assert.ok($('.title').length,page.id)
 assert.equal($('script,iframe,style').length,0)
 assert.equal($('[data-example]').length,page.examples.length,page.id)
 for(const button of $('[data-copy]').toArray()){
   const sample=$(button).closest('.sample')
   const text=sample.find('pre').text()
   const commands=text.split('\n').filter(line=>line.startsWith('$ '))
   const copied=copyText(text,sample.find('.filename').text())
   if(commands.length)transcripts++
   assert.equal(copied,commands.length?commands.map(line=>line.slice(2)).join('\n'):text,page.id)
 }
 for(const img of $('img').toArray())assert.ok(existsSync('public'+$(img).attr('src')))
 for(const l of $('a[href]').toArray()){
   const url=$(l).attr('href')
   if(/^(https?:|\.\.\/)/.test(url))continue
   const [file,hash]=url.split('#')
   const dest=pages.find(p=>p.id===(file.replace(/\.(html|md)$/,'')||page.id))
   assert.ok(dest,url)
   if(hash)assert.ok(dest.html.includes('id="'+hash+'"'),url)
   links++
 }
 for(const ex of page.examples){
   const f=projects[ex.key]
   const blank=practiceFiles({pages,projects},ex.key)
   assert.equal(blank[ex.file],'',ex.key)
   assert.ok(Object.entries(blank).every(([name,text])=>!name.endsWith('.rs')||!text))
   assert.ok(f['Cargo.toml']&&f[ex.file])
   assert.ok(ex.line<=f[ex.file].split('\n').length)
   blocks++
 }
}
console.log('Verified',transcripts,'terminal transcripts,',pages.length,'sections,',links,'internal links and',blocks,'editor links.')
