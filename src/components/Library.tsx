import { useState } from 'react'
import { flushSync } from 'react-dom'
import {
  ArrowUpRight,
  ArrowRight,
  Bookmark,
  ChevronLeft,
  ChevronRight,
  Search,
  X,
} from 'lucide-react'
import { categories, indexOf, tools, type Tool } from '../registry'
import { matches } from '../search'
import { Instrument } from './Instrument'

type Props = {
  page: string
  pins: string[]
  recent: string[]
  open: (t: Tool) => void
  pin: (id: string) => void
}
export function Library({ page, pins, recent, open, pin }: Props) {
  const [query, setQuery] = useState(''),
    [category, setCategory] = useState('All'),
    [preview, setPreview] = useState(0)
  const tool = tools[preview]
  function openPreview() {
    const animate =
      typeof document.startViewTransition === 'function' &&
      document.documentElement.dataset.motion === 'full' &&
      !matchMedia('(prefers-reduced-motion: reduce)').matches
    if (animate) {
      document.startViewTransition(() => flushSync(() => open(tool)))
    } else {
      open(tool)
    }
  }
  const pool =
    page === 'pinned'
      ? tools.filter((t) => pins.includes(t.id))
      : page === 'recent'
        ? recent.flatMap((id) => tools.filter((t) => t.id === id))
        : tools
  const filtered = pool.filter(
    (t) =>
      (category === 'All' || category === t.category) &&
      matches(query, [t.name, t.category, t.keywords].join(' ')),
  )
  const isHome = page === 'home'
  const title = isHome
    ? 'Workbench'
    : page === 'pinned'
      ? 'Pinned tools'
      : 'Recently used'
  return (
    <div className="page enter">
      <div className="pagehead">
        <div>
          <p className="eyebrow">
            <i /> {isHome ? 'Local workspace' : 'Your library'}
          </p>
          <h1>{title}</h1>
        </div>
      </div>
      {isHome && (
        <section className="feature">
          <div className="featuretext" key={tool.id}>
            <span className="eyebrow">
              <span className="signal" /> Instrument preview
            </span>
            <h2>{tool.name}</h2>
            <p>{tool.description}</p>
            <button className="primary" onClick={openPreview}>
              Open tool <ArrowUpRight size={16} />
            </button>
          </div>
          <div className="drawing">
            <Instrument tool={tool} />
            <div className="previewnav">
              <button
                aria-label="Previous preview"
                onClick={() =>
                  setPreview((preview + tools.length - 1) % tools.length)
                }
              >
                <ChevronLeft />
              </button>
              <code>
                {indexOf(tool)} / {String(tools.length).padStart(2, '0')}
              </code>
              <button
                aria-label="Next preview"
                onClick={() => setPreview((preview + 1) % tools.length)}
              >
                <ChevronRight />
              </button>
            </div>
          </div>
        </section>
      )}
      <section className="catalog">
        <div className="sectionline">
          <h2>
            {isHome ? 'Tool index' : 'Tools'}{' '}
            <small>{String(filtered.length).padStart(2, '0')}</small>
          </h2>
          <label className="inlineSearch">
            <Search />
            <input
              aria-label="Filter tools"
              placeholder="Filter tools…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            {query && (
              <button aria-label="Clear filter" onClick={() => setQuery('')}>
                <X />
              </button>
            )}
          </label>
        </div>
        <div className="filters" role="group" aria-label="Category">
          {['All', ...categories].map((c) => (
            <button
              key={c}
              aria-pressed={category === c}
              onClick={() => setCategory(c)}
            >
              {c === 'All' ? 'All tools' : c}
            </button>
          ))}
        </div>
        <div className="toolrows">
          {filtered.map((t) => (
            <div className="toolrow" key={t.id}>
              <button className="rowopen" onClick={() => open(t)}>
                <code>{indexOf(t)}</code>
                <span className={'toolicon tint-' + t.id}>
                  <t.icon />
                </span>
                <strong>{t.name}</strong>
                <span className="rowcategory">{t.category}</span>
                <ArrowRight className="openarrow" />
              </button>
              <button
                className="pin"
                aria-pressed={pins.includes(t.id)}
                aria-label={(pins.includes(t.id) ? 'Unpin ' : 'Pin ') + t.name}
                onClick={() => pin(t.id)}
              >
                <Bookmark />
              </button>
            </div>
          ))}
        </div>
        {!filtered.length && (
          <div className="empty">
            <h3>
              {pool.length
                ? 'No matching tools'
                : page === 'pinned'
                  ? 'Your pinboard is empty'
                  : 'No recent tools'}
            </h3>
            <p>
              {pool.length
                ? 'Try another filter or category.'
                : page === 'pinned'
                  ? 'Use the bookmark beside any tool to pin it here.'
                  : 'Open a tool from the workbench to add it here.'}
            </p>
          </div>
        )}
      </section>
    </div>
  )
}
