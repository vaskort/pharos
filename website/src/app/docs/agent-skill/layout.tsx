import { createDocMetadata } from '@/lib/seo'

export const metadata = createDocMetadata({
  title: 'Agent skill',
  description:
    'Install the Pharos agent skill so AI coding agents can find, trace and fix vulnerable npm dependencies with minimal breaking changes.',
  path: '/docs/agent-skill/',
})

export default function AgentSkillLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return children
}
