import {rust} from '@codemirror/lang-rust'
import {StreamLanguage} from '@codemirror/language'
import {toml} from '@codemirror/legacy-modes/mode/toml'
import {tags} from '@lezer/highlight'

const tomlLanguage=StreamLanguage.define({
  ...toml,
  tokenTable:{property:tags.propertyName,atom:tags.atom}
})

export function editorLanguage(file:string){
  if(file.endsWith('.rs'))return rust()
  if(/\.toml$/i.test(file))return tomlLanguage
  return []
}
