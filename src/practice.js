/**
 * Start every exercise file empty, including manifest exercises.
 * Keep only the Cargo metadata needed to build the other listings.
 * @param {import('./model').Book} book
 * @param {string} key
 * @returns {Record<string,string>}
 */
export function practiceFiles(book,key){
  const targets=new Set(book.pages.flatMap(page=>page.examples.filter(ex=>ex.key===key).map(ex=>ex.file)))
  return Object.fromEntries(Object.entries(book.projects[key]).map(([path,text])=>[
    path, /(^|\/)Cargo\.toml$/.test(path)&&!targets.has(path)?text:''
  ]))
}
