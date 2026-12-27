import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App.tsx'
import './index.css'
import { hydratePersistentStore } from './utils/persistentStore.ts'

const HARBOR_PERSIST_KEYS = [
  'freedock.settings.v1',
  'freedock.pinned.v1',
  'freedock.frecency.v1',
  'freedock_agy_chat_v1',
] as const

async function boot() {
  await hydratePersistentStore(HARBOR_PERSIST_KEYS)
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  )
}

void boot()
