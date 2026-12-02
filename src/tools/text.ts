const textLimit = 65536
function limit(input: string) {
  if (input.length > textLimit)
    throw new Error('Input exceeds 65,536 characters.')
}

export function statistics(input: string) {
  limit(input)
  return {
    Words: input.trim() ? input.trim().split(/\s+/u).length : 0,
    Characters: Array.from(input).length,
    Lines: input ? input.split(/\r\n|\r|\n/).length : 0,
    'UTF-8 bytes': new TextEncoder().encode(input).length,
  }
}

export function codec(input: string, encode: boolean) {
  limit(input)
  if (encode) {
    const bytes = new TextEncoder().encode(input)
    let binary = ''
    for (const byte of bytes) binary += String.fromCharCode(byte)
    return btoa(binary)
  }
  try {
    return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(
      Uint8Array.from(atob(input), (c) => c.charCodeAt(0)),
    )
  } catch {
    throw new Error('Enter Base64 containing valid UTF-8 text.')
  }
}

export function formatJson(input: string, compact: boolean) {
  limit(input)
  try {
    JSON.parse(input)
  } catch {
    throw new Error(
      'Check the JSON syntax, including quotes, commas and brackets.',
    )
  }
  // Reassemble validated tokens to retain duplicate keys, number literals and escape sequences.
  const tokens = input.match(
    /"(?:\\[\s\S]|[^"\\])*"|[{}\[\],:]|[^\s{}\[\],:"]+/g,
  )!
  if (compact) return tokens.join('')
  let depth = 0
  const line = () => '\n' + '  '.repeat(depth)
  const pieces: string[] = []
  let length = 0
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]
    let piece = token
    if (token === '{' || token === '[') {
      if (++depth > 128)
        throw new Error('Pretty printing supports up to 128 nesting levels.')
      if (!['}', ']'].includes(tokens[i + 1])) piece += line()
    } else if (token === '}' || token === ']') {
      depth--
      if (!['{', '['].includes(tokens[i - 1])) piece = line() + token
    } else if (token === ',') piece += line()
    else if (token === ':') piece += ' '
    length += piece.length
    if (length > 524288)
      throw new Error(
        'Indented output exceeds 512 Ki characters. Use compact mode.',
      )
    pieces.push(piece)
  }
  return pieces.join('')
}
