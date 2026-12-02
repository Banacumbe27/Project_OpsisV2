// Return a lower score for a better match, or Infinity when the term is unrelated.
function distance(a, b) {
  const rows = Array.from({ length: a.length + 1 }, () => Array(b.length + 1).fill(0))
  for (let i = 0; i <= a.length; i++) rows[i][0] = i
  for (let j = 0; j <= b.length; j++) rows[0][j] = j
  for (let i = 1; i <= a.length; i++) for (let j = 1; j <= b.length; j++) {
    rows[i][j] = Math.min(rows[i - 1][j] + 1, rows[i][j - 1] + 1, rows[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1))
    if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) rows[i][j] = Math.min(rows[i][j], rows[i - 2][j - 2] + 1)
  }
  return rows[a.length][b.length]
}
export function termScore(term, value) {
  const q = term.toLocaleLowerCase(), text = value.toLocaleLowerCase()
  if (!q) return 0
  if (q.length > 64) return Infinity
  const limit = q.length >= 8 ? 2 : 1
  let best = Infinity
  const words = text.split(/[^\p{L}\p{N}]+/u).filter(Boolean)
  // Compare the joined form too, so spacing and punctuation differences match.
  const candidates = words.length > 1 ? [...words, words.join('')] : words
  for (const word of candidates) {
    if (!word || word.length > 128) continue
    if (Math.abs(word.length - q.length) <= limit) best = Math.min(best, distance(q, word))
    if (word.length > q.length) {
      for (let length = Math.max(1, q.length - limit); length <= Math.min(word.length, q.length + limit); length++) {
        best = Math.min(best, distance(q, word.slice(0, length)))
      }
    }
  }
  return best <= limit ? best : Infinity
}
export function searchScore(query, values) {
  const terms = query.trim().split(/\s+/).filter(Boolean)
  let joinedScore = Infinity
  if (terms.length > 1) {
    for (const value of values) joinedScore = Math.min(joinedScore, termScore(terms.join(''), value))
  }
  let score = 0
  for (const term of terms) {
    let best = Infinity
    for (const value of values) best = Math.min(best, termScore(term, value))
    if (!Number.isFinite(best)) return joinedScore
    score += best
  }
  return Math.min(score, joinedScore)
}
