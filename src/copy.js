/** Copy commands from a terminal transcript without its prompts or output.
 * @param {string} text
 * @param {string} language
 */
export function copyText(text, language) {
  if (!/^(terminal|output|console|shell|sh|bash|zsh|shell-session|code)$/i.test(language) ||
      !/^\$[ \t]/.test(text)) return text

  const commands = []
  let continued = false
  for (const line of text.split(/\r?\n/)) {
    if (!continued && !/^\$[ \t]/.test(line)) continue
    const command = line.replace(continued ? /^> / : /^\$[ \t]/, '')
    commands.push(command)
    continued = /(?:^|[^\\])(?:\\\\)*\\$/.test(command)
  }
  return commands.join('\n')
}
