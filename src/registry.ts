import { lazy } from 'react'
import {
  Contrast,
  Binary,
  Braces,
  CaseSensitive,
  Ruler,
  FileCode2,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import type { ComponentType, LazyExoticComponent } from 'react'

export type Tool = {
  id: string
  name: string
  category: string
  description: string
  keywords: string
  input: string
  output: string
  icon: LucideIcon
  workspace: LazyExoticComponent<ComponentType>
}

export const tools: Tool[] = [
  {
    id: 'contrast',
    name: 'Contrast meter',
    category: 'Colour',
    description:
      'Measure the contrast between two colours and check text legibility against WCAG thresholds.',
    keywords: 'accessibility wcag ratio foreground background',
    input: 'Two sRGB colours',
    output: 'Contrast ratio',
    icon: Contrast,
    workspace: lazy(() => import('./tools/Contrast')),
  },
  {
    id: 'json',
    name: 'JSON formatter',
    category: 'Developer',
    description:
      'Validate, indent or compact JSON while preserving number precision and key order.',
    keywords: 'pretty print minify syntax',
    input: 'JSON text',
    output: 'Formatted JSON',
    icon: Braces,
    workspace: lazy(() => import('./tools/Json')),
  },
  {
    id: 'words',
    name: 'Word counter',
    category: 'Text',
    description:
      'Count words, Unicode characters and lines as you edit a passage.',
    keywords: 'writing length statistics',
    input: 'Plain text',
    output: 'Text statistics',
    icon: CaseSensitive,
    workspace: lazy(() => import('./tools/Words')),
  },
  {
    id: 'base',
    name: 'Number bases',
    category: 'Developer',
    description:
      'Translate signed integers between binary, octal, decimal and hexadecimal.',
    keywords: 'conversion hex radix integer binary',
    input: 'Integer',
    output: 'Four number bases',
    icon: Binary,
    workspace: lazy(() => import('./tools/Base')),
  },
  {
    id: 'type',
    name: 'Type scale',
    category: 'Typography',
    description:
      'Convert pixels to rem units and back with an adjustable root font size.',
    keywords: 'font size px rem css',
    input: 'Type measurement',
    output: 'Converted size',
    icon: Ruler,
    workspace: lazy(() => import('./tools/Type')),
  },
  {
    id: 'codec',
    name: 'Base64 codec',
    category: 'Text',
    description:
      'Encode Unicode text as Base64 or decode Base64 into readable UTF-8.',
    keywords: 'decode encode encoding utf8',
    input: 'Text or Base64',
    output: 'Base64 or text',
    icon: FileCode2,
    workspace: lazy(() => import('./tools/Codec')),
  },
]

export const categories = [...new Set(tools.map((tool) => tool.category))]
export const indexOf = (tool: Tool) =>
  String(tools.indexOf(tool) + 1).padStart(2, '0')
