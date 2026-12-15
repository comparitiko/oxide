import {chatPreferences,type ChatPreferences} from './chat'
export type Files = Record<string,string>
export type Example = {key:string,file:string,line:number,note:string}
export type Page = {id:string,title:string,num:string,chapter:number,examples:Example[],html:string}
export type Book = {pages:Page[],projects:Record<string,Files>,license:string,revision:string}
export type Position={head:number,anchor:number,scroll:number}
export type Issue={level:string,summary:string,text:string,code?:string,span?:{file_name:string,line_start:number,column_start:number,column_end:number}}
export type Draft = {
 files:Files, file:string, positions:Record<string,Position>, args:string, ignoreCase:boolean,
 output:string, issues:Issue[], stale:boolean, command:string, status:string, hints:number[]
}
export type Attempt = {title:string,time:number,draft:Draft}
export type Entry = {id:number,title:string,time:number}
export type Theme = 'light'|'dark'|'system'
export type Session = {
 chat:ChatPreferences,
 theme:Theme,
 page:string, key:string, mode:string, size:number, ratio:number, height:number, bin:string,
 scroll:Record<string,{index:number,offset:number,y:number}>,
 notes:Record<string,string>, bookmarks:string[], complete:string[], choices:Record<string,string>,
 visited:Record<string,string>, pinned:boolean
}
export function initial():Session{
 return {chat:chatPreferences(),theme:'light',page:'title-page', key:'scratch', mode:'both',size:20,ratio:51,height:41,bin:'',
 scroll:{},notes:{},bookmarks:[],complete:[],choices:{},visited:{},pinned:false}
}
export const scratch:Files={'Cargo.toml':'[package]\nname = "playground"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n','src/main.rs':'fn main() {\n    println!("Hello, world!");\n}\n'}
export function fresh(files:Files,file?:string):Draft{
 return {files:{...files},file:file || (files['src/main.rs']?'src/main.rs':Object.keys(files).find(f=>f.endsWith('.rs'))||'Cargo.toml'),positions:{},args:files['poem.txt']?'body poem.txt':'',ignoreCase:false,output:'',issues:[],stale:false,command:'',status:'',hints:[]}
}
export function tips(key:string,chapter:number,issue?:Issue):string[]{
 const byError:Record<string,string[]>={
 E0384:['Find the first binding. Rust variables are immutable by default.','To allow reassignment, add mut between let and the variable name in the declaration.'],
 E0382:['Find where the value moved. Who owns it after that line?','Borrow it with & if the function only needs to read it. Use clone() if you really need another owned value.'],
 E0308:['Compare the expected and actual types in the diagnostic.','Check for a trailing semicolon. It can turn an expression into a statement that returns ().'],
 E0502:['Find the shared reference that is still in use.','Move its last use before the mutable borrow or narrow its scope.'],
 E0499:['Look for two mutable borrows whose lifetimes overlap.','Finish using the first reference before taking the second.'],
 E0596:['Look for a mutable borrow of an immutable binding.','If the value should change, make the binding mutable or pass a mutable reference.'],
 E0277:['Find the trait bound that failed in the diagnostic.','Check which concrete type is missing that trait. Can you derive it or adjust the bound?'],
 E0282:['The compiler needs more type information.','Add a type annotation at the binding or supply a generic parameter explicitly.']
 }
 if(issue?.code&&byError[issue.code])return byError[issue.code]
 if(key.includes('variables-are-immutable'))return byError.E0384
 const chapterTips:Record<number,string>={
 1:'Start with fn main(). Change the text inside println! and run again.',
 2:'The program waits at read_line. Send a guess from the input field below the terminal.',
 3:'Follow each let binding. A new let can shadow a name and introduce a different type.',
 4:'Track the owner of each value. Mark where it moves and when each borrow ends.',
 5:'Compare how the same data is passed to a function and to a method taking &self.',
 6:'List every possible variant. Does your match expression handle all of them?',
 7:'Open the project files. Follow each mod declaration from the crate root to its source file.',
 8:'Check what happens when the collection is empty or the requested key is missing.',
 9:'Read the return type. Decide whether to handle an error here or propagate it with ?.',
 10:'Try substituting a concrete type for each generic parameter. Which operations must it support?',
 11:'Choose Test from the Run menu. Change an assertion and compare the failure with the source.',
 12:'Set program arguments in Run settings. Try body poem.txt when the poem is present.',
 13:'Trace where the iterator is consumed. Check the item type after each adapter.',
 14:'Look at Cargo.toml to see which packages belong to this workspace.',
 15:'Draw the owners and pointers. Check which values are shared and when each is dropped.',
 16:'Identify the values moved into each thread. Consider what happens before join returns.',
 17:'Find what drives the future to completion. Arguments for URLs go in Run settings.',
 18:'Identify which behavior belongs to a trait and which data each implementation stores.',
 19:'Track whether each pattern moves, borrows, or ignores its input.',
 20:'Start with the type and visibility of each item. Check the full project for supporting code.',
 21:'After starting the server, visit the local address from the listing. Stop it before changing examples.'
 }
 return [chapterTips[chapter]||'Try changing one value and predict the result before you run the program.',
 issue?'Read the first diagnostic and follow its location. Fix one issue at a time, then check again.':'Compare your draft with the original listing. Use Check to validate it without running the program.']
}
