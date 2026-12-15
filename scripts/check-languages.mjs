import assert from 'node:assert/strict'
import {EditorState} from '@codemirror/state'
import {syntaxTree} from '@codemirror/language'
import {highlightTree,tags} from '@lezer/highlight'
import {editorLanguage} from '../src/languages.ts'

const doc='[package]\nname = "oxide"\npublish = false\ncount = 42 # test'
for(const file of ['app/Cargo.toml','settings.TOML']){
  const state=EditorState.create({doc,extensions:[editorLanguage(file)]})
  const tokens=new Map()
  const styles=['atom','propertyName','string','number','comment']
  highlightTree(syntaxTree(state),{
    style:types=>styles.find(k=>types.includes(tags[k]))??null
  },(from,to,style)=>tokens.set(doc.slice(from,to),style))
  for(const [text,style] of Object.entries({'[package]':'atom',name:'propertyName','"oxide"':'string',false:'atom',42:'number','# test':'comment'})){
    assert.equal(tokens.get(text),style,text)
  }
}
assert.deepEqual(editorLanguage('notes.toml.txt'),[])
assert.equal(editorLanguage('main.rs').language.name,'rust')
console.log('TOML highlighting and language selection passed')
