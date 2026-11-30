import { mount } from 'svelte'
import '@fontsource-variable/inter'
import './app.css'
import App from './App.svelte'
import { appVisibility } from './lib/stores/appVisibility.svelte'

appVisibility.start()

const app = mount(App, {
  target: document.getElementById('app')!,
})

export default app
