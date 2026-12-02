export function matches(query: string, label: string) {
  const content = label.toLowerCase()
  return query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .every((word) => {
      let pos = -1
      for (const char of word) {
        pos = content.indexOf(char, pos + 1)
        if (pos < 0) return false
      }
      return true
    })
}
