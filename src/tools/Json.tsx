import { useState } from 'react'
import { Field, Options, Result } from './Fields'
import { formatJson } from './text'
export default function Json() {
  const [text, setText] = useState('{"unit":"px","values":[8,16,24]}'),
    [mode, setMode] = useState('Indent')
  return (
    <div className="workgrid">
      <section>
        <Options
          label="Format"
          options={['Indent', 'Compact']}
          value={mode}
          change={setMode}
        />
        <Field label="JSON input">
          <textarea
            spellCheck={false}
            maxLength={65536}
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
        </Field>
      </section>
      <Result
        key={mode + text}
        compute={() => formatJson(text, mode === 'Compact')}
      />
    </div>
  )
}
