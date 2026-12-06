<script setup>
import { computed, reactive, ref, watch, onMounted, onBeforeUnmount } from 'vue'
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core'
import { open, confirm } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'
import ViewGrid from './ViewGrid.vue'
import aboutPhoto from './assets/about_photo.jpg'
import PhotoToolbar from './PhotoToolbar.vue'
import AiIndexSettings from './AiIndexSettings.vue'
import SearchSuggestions from './SearchSuggestions.vue'
import { foldersForModel } from './aiFolderSettings'

const activities = ref([])
const activitiesOpen = ref(false)
const indexingOpen = ref(false)
function dismissActivity(id) { activities.value = activities.value.filter(item => item.id !== id); if (activityToast.value?.id === id) activityToast.value = null; unreadActivities.value = Math.min(unreadActivities.value, activities.value.length) }
const activitiesArea = ref(null)
function closeActivitiesOutside(event) { if (activitiesOpen.value && !activitiesArea.value?.contains(event.target)) activitiesOpen.value = false }
onMounted(() => document.addEventListener('pointerdown', closeActivitiesOutside))
onBeforeUnmount(() => { document.removeEventListener('pointerdown', closeActivitiesOutside); clearTimeout(activityToastTimer) })
const unreadActivities = ref(0)
const activityToast = ref(null)
let activityToastTimer
function addActivity(item) { const entry = { ...item, id: crypto.randomUUID(), time: new Date() }; activities.value = [entry, ...activities.value].slice(0, 100); if (!activitiesOpen.value) { unreadActivities.value++; activityToast.value = entry; clearTimeout(activityToastTimer); activityToastTimer = setTimeout(() => { activityToast.value = null }, 3500) } }
function toggleActivities() { activitiesOpen.value = !activitiesOpen.value; if (activitiesOpen.value) { unreadActivities.value = 0; activityToast.value = null; clearTimeout(activityToastTimer) } }
const settingsOpen = ref(false)
const settingsSection = ref('Library')
const folders = ref(JSON.parse(localStorage.getItem('opsis-folders') || '[]').map(f => ({ ...f, enabled: f.enabled !== false, error: '' })))
const selected = ref([])
const anchor = ref(null)
const editing = ref(null)
function saveFolders() { localStorage.setItem('opsis-folders', JSON.stringify(folders.value.map(({ path, recursive, enabled }) => ({ path, recursive, enabled })))) }
async function validate(folder) {
  if (!folder.path.trim()) { folder.error = 'Enter a folder path'; return }
  const path = folder.path
  try { await invoke('validate_folder', { path }); if (folder.path === path) folder.error = '' }
  catch (e) { if (folder.path === path) folder.error = String(e) }
  saveFolders()
}
folders.value.forEach(validate)
async function addFolder() { try { const path = await open({ directory: true, multiple: false }); if (!path) return; if (folders.value.some(folder => folder.path === path)) return; const folder = { path, recursive: true, enabled: true, error: '' }; folders.value.push(folder); selected.value = [folders.value.length - 1]; await validate(folder); saveFolders() } catch (e) { error.value = String(e) } }
function removeFolders() { folders.value = folders.value.filter((_, i) => !selected.value.includes(i)); selected.value = []; anchor.value = null; editing.value = null; saveFolders() }
function selectFolder(i, event) {
  if (event.shiftKey && anchor.value !== null) { const a = Math.min(anchor.value, i), b = Math.max(anchor.value, i); selected.value = Array.from({ length: b - a + 1 }, (_, n) => a + n) }
  else if (event.metaKey || event.ctrlKey) { selected.value = selected.value.includes(i) ? selected.value.filter(n => n !== i) : [...selected.value, i]; anchor.value = i }
  else { selected.value = [i]; anchor.value = i }
}
async function browse(folder) { try { const path = await open({ directory: true, multiple: false }); if (path) { folder.path = path; await validate(folder) } } catch (e) { folder.error = String(e) } }
function finishEdit(folder) { editing.value = null; validate(folder); saveFolders() }
const view = ref('photos')
const tabSearch = reactive(Object.fromEntries(['photos', 'folders', 'trash'].map(key => [key, { query: '', search: { text: '', type: 'text' }, tags: [] }])))
const query = computed({ get: () => tabSearch[view.value].query, set: value => { const state = tabSearch[view.value]; state.query = value; if (!value.trim()) state.search = { text: '', type: 'text' } } })
const search = computed({ get: () => tabSearch[view.value].search, set: value => { tabSearch[view.value].search = value } })
const selectedTags = computed({ get: () => tabSearch[view.value].tags, set: value => { tabSearch[view.value].tags = value } })
function submitSearch(item) { if (item.type === 'text') { search.value = { text: item.label.trim(), type: 'text' }; return } if (!selectedTags.value.some(tag => tag.type === item.type && tag.label.toLocaleLowerCase() === item.label.toLocaleLowerCase())) selectedTags.value = [...selectedTags.value, { label: item.label, type: item.type }]; query.value = ''; search.value = { text: '', type: 'text' } }
function removeTag(index) { selectedTags.value = selectedTags.value.filter((_, i) => i !== index) }
const files = ref([])
const loading = ref(false)
const error = ref('')
function loadAiPreferences() {
  try { const saved = JSON.parse(localStorage.getItem('opsis-ai-indexing') || '{}'); return { ocrEnabled: saved.ocrEnabled === true, objectConfidence: typeof saved.objectConfidence === 'number' && saved.objectConfidence >= 0 && saved.objectConfidence <= 1 ? saved.objectConfidence : 0.25, device: ['auto','cpu','gpu'].includes(saved.device) ? saved.device : 'cpu', scope: saved.scope === 'selected' ? 'selected' : 'all', folders: Array.isArray(saved.folders) ? saved.folders.filter(path => typeof path === 'string') : [], folderModels: saved.folderModels && typeof saved.folderModels === 'object' && !Array.isArray(saved.folderModels) ? saved.folderModels : {}, objectPaused: typeof saved.objectPaused === 'boolean' ? saved.objectPaused : saved.paused === true, scenePaused: typeof saved.scenePaused === 'boolean' ? saved.scenePaused : saved.paused === true, objectEnabled: true, sceneEnabled: true, topK: Number.isInteger(saved.topK) && saved.topK >= 1 && saved.topK <= 46 ? saved.topK : 3, threshold: typeof saved.threshold === 'number' && saved.threshold >= -1 && saved.threshold <= 1 ? saved.threshold : null } }
  catch { return { ocrEnabled: false, objectConfidence: 0.25, device: 'cpu', scope: 'all', folders: [], folderModels: {}, objectPaused: false, scenePaused: false, objectEnabled: true, sceneEnabled: true, topK: 3, threshold: null } }
}
const aiPreferences = ref(loadAiPreferences())
const modelStatus = ref({ object: false, scene: false, text: false })
async function refreshModelStatus() { try { modelStatus.value = await invoke('model_status') } catch (e) { console.error('Could not check models:', e) } }
async function modelChanged(status) { if (status) modelStatus.value = status; else await refreshModelStatus(); await configureIndexer() }
const busyModules = ref({}), modelProgress = ref({}), modelError = ref('')
const moduleNames = { object: 'Object', scene: 'Scene', text: 'Text' }
async function changeModel(module, install) {
  if (busyModules.value[module]) return
  if (!install) { const accepted = await confirm(`Uninstall ${moduleNames[module]} model? Existing indexing data will be kept.`, { title: `Uninstall ${moduleNames[module]} model`, kind: 'warning', okLabel: 'Uninstall', cancelLabel: 'Cancel' }); if (!accepted) return }
  busyModules.value = { ...busyModules.value, [module]: install ? 'install' : 'remove' }; modelProgress.value = { ...modelProgress.value, [module]: 0 }; modelError.value = ''
  try {
    if (!install) { if (module === 'object') aiPreferences.value.objectPaused = true; else if (module === 'scene') aiPreferences.value.scenePaused = true; else aiPreferences.value.ocrEnabled = false }
    await invoke(install ? 'install_model' : 'remove_model', { module })
    await modelChanged()
    addActivity({ message: `${moduleNames[module]} model ${install ? 'installed' : 'uninstalled'}.`, type: 'success' })
  } catch (e) { modelError.value = String(e); addActivity({ message: `${moduleNames[module]} model: ${String(e)}`, type: 'error' }) }
  finally { const next = { ...busyModules.value }; delete next[module]; busyModules.value = next }
}
const aiWorker = ref({ running: false, error: null })
const aiRevision = ref(0)
const photoTags = ref({})
const sceneTags = ref({})
const sceneWorker = ref({ running: false, error: null })
const ocrWorker = ref({ running: false, error: null })
const ocrMatches = ref(new Set())
let ocrSearchId = 0
async function refreshOcrSearch() {
  const id = ++ocrSearchId, term = search.value.text.trim()
  if (!term) { ocrMatches.value = new Set(); return }
  try { const paths = await invoke('ocr_search', { query: term }); if (id === ocrSearchId) ocrMatches.value = new Set(paths) }
  catch (e) { if (id === ocrSearchId) { ocrMatches.value = new Set(); console.error('OCR search failed:', e) } }
}
watch(() => search.value.text, refreshOcrSearch)
async function configureOcr() { try { await invoke('configure_ocr', { folders: foldersForModel(folders.value, aiPreferences.value, 'text'), enabled: aiPreferences.value.ocrEnabled && modelStatus.value.text }) } catch (e) { ocrWorker.value = { running: false, error: String(e) } } }
watch(() => [JSON.stringify(foldersForModel(folders.value, aiPreferences.value, 'text')), aiPreferences.value.ocrEnabled, modelStatus.value.text, loading.value], configureOcr)
const objectFolders = computed(() => foldersForModel(folders.value, aiPreferences.value, 'object'))
const sceneFolders = computed(() => foldersForModel(folders.value, aiPreferences.value, 'scene'))
const activityCounts = ref({})
let countRequest = 0
watch(() => [aiRevision.value, JSON.stringify(objectFolders.value), JSON.stringify(sceneFolders.value), JSON.stringify(foldersForModel(folders.value, aiPreferences.value, 'text'))], async () => {
  const id = ++countRequest
  const requests = [['object', 'indexing_counts', objectFolders.value], ['scene', 'scene_counts', sceneFolders.value], ['text', 'ocr_counts', foldersForModel(folders.value, aiPreferences.value, 'text')]]
  const results = await Promise.allSettled(requests.map(([, command, paths]) => invoke(command, { folders: paths })))
  if (id === countRequest) activityCounts.value = Object.fromEntries(results.flatMap((result, i) => result.status === 'fulfilled' ? [[requests[i][0], result.value]] : []))
}, { immediate: true })
const activeTasks = computed(() => Object.entries(busyModules.value).map(([module, operation]) => ({ id: module, label: `${moduleNames[module]} model ${operation === 'install' ? 'download' : 'uninstall'}`, percent: operation === 'install' ? (modelProgress.value[module] || 0) : null })))
const indexTasks = computed(() => ['object', 'scene', 'text'].filter(module => modelStatus.value[module]).map(module => {
  const worker = { object: aiWorker.value, scene: sceneWorker.value, text: ocrWorker.value }[module]
  const paused = module === 'object' ? aiPreferences.value.objectPaused : module === 'scene' ? aiPreferences.value.scenePaused : !aiPreferences.value.ocrEnabled
  const c = activityCounts.value[module], total = c ? c.indexed + c.pending + c.failed : 0
  return { module, label: `${moduleNames[module]} indexing`, paused, running: worker.running, error: worker.error, total, indexed: c?.indexed || 0, complete: !!(total && c.pending === 0 && c.failed === 0 && !worker.running && !worker.error), percent: total ? Math.round((c.indexed + c.failed) / total * 100) : 0 }
}))
const backgroundCount = computed(() => activeTasks.value.length + indexTasks.value.filter(task => task.running).length)
function toggleIndexTask(module) { if (module === 'object') aiPreferences.value.objectPaused = !aiPreferences.value.objectPaused; else if (module === 'scene') aiPreferences.value.scenePaused = !aiPreferences.value.scenePaused; else aiPreferences.value.ocrEnabled = !aiPreferences.value.ocrEnabled }
async function restartIndexTask(module) {
  if (module === 'object') return indexAction('reindex_photos')
  if (module === 'scene') return resetSceneIndex(false)
  try { await invoke('reindex_ocr', { folders: foldersForModel(folders.value, aiPreferences.value, 'text') }); await configureOcr(); aiRevision.value++ }
  catch (e) { addActivity({ message: `Text reindex failed: ${String(e)}`, type: 'error' }) }
}

async function configureObject() {
  try { await invoke('configure_indexer', { folders: objectFolders.value, device: aiPreferences.value.device, confidence: aiPreferences.value.objectConfidence, paused: aiPreferences.value.objectPaused || !aiPreferences.value.objectEnabled || !modelStatus.value.object }) }
  catch (e) { aiWorker.value = { running: false, error: String(e) } }
}
async function configureScene() {
  try { await invoke('configure_scenes', { folders: sceneFolders.value, device: aiPreferences.value.device, enabled: aiPreferences.value.sceneEnabled && !aiPreferences.value.scenePaused && modelStatus.value.scene }) }
  catch (e) { sceneWorker.value = { running: false, error: String(e) } }
}
async function configureIndexer() { await Promise.all([configureObject(), configureScene(), configureOcr()]) }
watch(() => [JSON.stringify(objectFolders.value), aiPreferences.value.objectPaused, aiPreferences.value.objectEnabled, aiPreferences.value.device, aiPreferences.value.objectConfidence, modelStatus.value.object, loading.value], configureObject)
watch(() => [JSON.stringify(sceneFolders.value), aiPreferences.value.scenePaused, aiPreferences.value.sceneEnabled, aiPreferences.value.device, modelStatus.value.scene, loading.value], configureScene)
async function customScenesChanged() {
  aiRevision.value++
  await refreshTags()
  await configureIndexer()
}
async function resetSceneIndex(failedOnly) {
  try { await invoke('reset_scenes', { folders: sceneFolders.value, failedOnly }); await configureIndexer(); aiRevision.value++ }
  catch (e) { sceneWorker.value = { running: false, error: String(e) } }
}
async function indexAction(action) {
  try { await invoke(action, { folders: objectFolders.value }) }
  catch (e) { aiWorker.value = { running: false, error: String(e) } }
}
async function refreshTags() { try { const [objects, scenes] = await Promise.all([invoke('indexed_tags'), invoke('scene_scores')]); photoTags.value = objects; sceneTags.value = scenes } catch (e) { console.error('Could not load photo tags:', e) } }
let stopDownloadEvents
let stopOcrEvents
let stopIndexEvents
let stopSceneEvents
let refreshTimer
onMounted(async () => {
  try {
    stopDownloadEvents = await listen('model-download-progress', event => { const { module, downloaded, total } = event.payload; if (busyModules.value[module] === 'install') modelProgress.value = { ...modelProgress.value, [module]: total ? Math.round(downloaded / total * 100) : 0 } })
    stopOcrEvents = await listen('ocr-progress', event => { ocrWorker.value = event.payload; if (!refreshTimer) refreshTimer = setTimeout(async () => { refreshTimer = null; aiRevision.value++; if (search.value.text) await refreshOcrSearch(); await refreshTags() }, 500) })
    stopIndexEvents = await listen('index-progress', event => {
      aiWorker.value = event.payload
      if (!refreshTimer) refreshTimer = setTimeout(async () => { refreshTimer = null; aiRevision.value++; await refreshTags() }, 500)
    })
    stopSceneEvents = await listen('scene-progress', event => {
      sceneWorker.value = event.payload
      if (!refreshTimer) refreshTimer = setTimeout(async () => { refreshTimer = null; aiRevision.value++; await refreshTags() }, 500)
    })
    await refreshModelStatus()
    await refreshTags()
    await configureIndexer()
  } catch (e) { aiWorker.value = { running: false, error: String(e) } }
})
onBeforeUnmount(() => { stopDownloadEvents?.(); stopOcrEvents?.(); stopIndexEvents?.(); stopSceneEvents?.(); clearTimeout(refreshTimer) })
const sceneParents = { forest: 'nature', mountains: 'nature', sea: 'nature', beach: 'nature', desert: 'nature', city: 'urban', buildings: 'urban' }
function activeScenes(photo) {
  return (sceneTags.value[photo.path] || []).slice(0, aiPreferences.value.topK).filter(([, score]) => aiPreferences.value.threshold == null || score >= aiPreferences.value.threshold)
}
function sceneScore(photo, term) {
  const scores = activeScenes(photo).filter(([label]) => label === term || sceneParents[label] === term).map(([, score]) => score)
  return scores.length ? Math.max(...scores) : null
}
function matchesPhoto(photo) {
  function matches(item) {
    const term = item.label.toLocaleLowerCase()
    if (item.type === 'text' && (photo.name.toLocaleLowerCase().includes(term) || ocrMatches.value.has(photo.path))) return true
    if (item.type !== 'scene' && (photoTags.value[photo.path] || []).some(tag => tag.toLocaleLowerCase() === term)) return true
    return item.type !== 'object' && activeScenes(photo).some(([tag]) => tag.toLocaleLowerCase() === term || sceneParents[tag]?.toLocaleLowerCase() === term)
  }
  return selectedTags.value.every(matches) && (!search.value.text || matches({ label: search.value.text, type: 'text' }))
}

const trashPhotos = ref([])
const trashLoading = ref(false)
const trashError = ref('')
const trashSettingsError = ref('')
const trail = ref([])
const folderContents = ref({ folders: [], photos: [], skipped: 0 })
const folderError = ref('')
const folderLoading = ref(false)
const includeSubfolders = ref(false)
function initialDisplay(key) {
  const defaults = { sort: 'modified', direction: 'desc', mode: 'grid', columns: 3 }
  try { const saved = JSON.parse(localStorage.getItem(key)); return { sort: ['modified','name','size','type'].includes(saved?.sort) ? saved.sort : defaults.sort, direction: ['asc','desc'].includes(saved?.direction) ? saved.direction : defaults.direction, mode: ['grid','list'].includes(saved?.mode) ? saved.mode : defaults.mode, columns: Number.isInteger(saved?.columns) && saved.columns >= 2 && saved.columns <= 12 ? saved.columns : defaults.columns } } catch { return defaults }
}
const libraryDisplay = ref(initialDisplay('opsis-library-display'))
const folderDisplay = ref(initialDisplay('opsis-folder-display'))
watch(libraryDisplay, value => localStorage.setItem('opsis-library-display', JSON.stringify(value)), { deep: true })
watch(folderDisplay, value => localStorage.setItem('opsis-folder-display', JSON.stringify(value)), { deep: true })
function sortPhotos(items, settings) {
  const direction = settings.direction === 'asc' ? 1 : -1
  const sceneQuery = search.value.text.trim().toLowerCase()
  return [...items].sort((a, b) => {
    if (sceneQuery && search.value.type !== 'object') { const as = sceneScore(a, sceneQuery), bs = sceneScore(b, sceneQuery); if (as != null || bs != null) { if (as == null) return 1; if (bs == null) return -1; if (as !== bs) return bs - as } }
    let comparison = 0
    if (settings.sort === 'modified' || settings.sort === 'size') {
      const aValue = a[settings.sort], bValue = b[settings.sort]
      if (aValue == null || bValue == null) return aValue == null && bValue == null ? a.name.localeCompare(b.name) : aValue == null ? 1 : -1
      comparison = aValue - bValue
    } else if (settings.sort === 'type') comparison = a.name.split('.').pop().localeCompare(b.name.split('.').pop(), undefined, { sensitivity: 'base' })
    else comparison = a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true })
    return comparison * direction || a.name.localeCompare(b.name) || a.path.localeCompare(b.path)
  })
}
let browseId = 0
const sortedFolders = computed(() => [...folderContents.value.folders].sort((a, b) => a.name.localeCompare(b.name)))
const folderPhotos = computed(() => {
  const items = sortPhotos(folderContents.value.photos.filter(matchesPhoto), folderDisplay.value)
  return items.map(photo => ({ ...photo, url: convertFileSrc(photo.path) }))
})
function showFolders() { view.value = 'folders' }
function openFolder(folder) { trail.value = [...trail.value, folder] }
async function loadFolder() {
  const id = ++browseId
  const current = trail.value.at(-1)
  folderContents.value = { folders: [], photos: [], skipped: 0 }
  folderError.value = ''
  if (!current) { folderLoading.value = false; return }
  folderLoading.value = true
  try {
    const result = await invoke('browse_folder', { path: current.path, recursive: includeSubfolders.value })
    if (id === browseId) folderContents.value = result
  } catch (e) { if (id === browseId) folderError.value = String(e) }
  finally { if (id === browseId) folderLoading.value = false }
}
watch([trail, includeSubfolders], loadFolder)
watch(() => folders.value.filter(f => f.enabled && f.path.trim()).map(f => f.path), paths => {
  if (trail.value.length && !paths.includes(trail.value[0].path)) trail.value = []
})
async function openTrash() {
  view.value = 'trash'
  trashLoading.value = true
  trashError.value = ''
  trashSettingsError.value = ''
  try { trashPhotos.value = await invoke('list_trashed_photos') }
  catch (e) { trashPhotos.value = []; trashError.value = String(e) }
  finally { trashLoading.value = false }
}
async function openTrashSettings() {
  trashSettingsError.value = ''
  try { await invoke('open_full_disk_access_settings') }
  catch (e) { trashSettingsError.value = `Could not open settings: ${String(e)}` }
}
const filteredTrash = computed(() => sortPhotos(trashPhotos.value.filter(photo => !selectedTags.value.length && photo.name.toLowerCase().includes(search.value.text.trim().toLowerCase())), libraryDisplay.value).map(photo => ({ ...photo, url: convertFileSrc(photo.path) })))

const folderPreviews = computed(() => {
  const result = new Map()
  for (const photo of files.value) {
    const normalized = photo.path.replace(/\\/g, '/')
    let parent = normalized.slice(0, normalized.lastIndexOf('/'))
    while (parent) {
      const item = result.get(parent) || { count: 0, cover: photo.path }
      item.count++
      result.set(parent, item)
      const next = parent.lastIndexOf('/')
      if (next <= 0) break
      parent = parent.slice(0, next)
    }
  }
  return result
})
function folderPreview(path) { return folderPreviews.value.get(path.replace(/\\/g, '/').replace(/\/+$/, '')) }
const photos = computed(() => files.value.map(photo => ({ ...photo, url: convertFileSrc(photo.path) })))
const filteredPhotos = computed(() => sortPhotos(photos.value.filter(matchesPhoto), libraryDisplay.value))

async function loadPhotos() {
  const scanId = ++latestScan
  loading.value = true
  error.value = ''
  try {
    const sources = folders.value.filter(folder => folder.enabled && folder.path.trim() && !folder.error)
    const catalogFolders = sources.map(folder => ({ path: folder.path, recursive: folder.recursive !== false }))
    const cached = await invoke('cached_photos', { folders: catalogFolders })
    if (scanId !== latestScan) return
    files.value = cached
    const positions = new Map(files.value.map((photo, index) => [photo.path, index]))
    const results = await Promise.allSettled(sources.map(folder => {
      const onBatch = new Channel()
      onBatch.onmessage = batch => {
        if (scanId !== latestScan) return
        for (const photo of batch) {
          if (positions.has(photo.path)) files.value[positions.get(photo.path)] = photo
          else { positions.set(photo.path, files.value.length); files.value.push(photo) }
        }
      }
      return invoke('scan_photos', { path: folder.path, recursive: folder.recursive !== false, onBatch })
    }))
    if (scanId !== latestScan) return
    const refreshed = await invoke('cached_photos', { folders: catalogFolders })
    if (scanId !== latestScan) return
    files.value = refreshed
    const skipped = results.reduce((count, result) => count + (result.status === 'fulfilled' ? result.value : 1), 0)
    if (skipped) error.value = `Some folders could not be accessed (${skipped} skipped).`
  } catch (e) {
    if (scanId === latestScan) error.value = `Could not load local photos: ${String(e)}`
  } finally {
    if (scanId === latestScan) loading.value = false
  }
}
let latestScan = 0
watch(() => JSON.stringify(folders.value.filter(folder => folder.enabled && folder.path.trim() && !folder.error).map(folder => [folder.path, folder.recursive !== false])), loadPhotos, { immediate: true })
</script>

<template>
  <div class="app-shell" :class="{ 'settings-open': settingsOpen }">
    <div v-if="settingsOpen" class="settings-overlay" @click.self="settingsOpen = false" @keydown.esc="settingsOpen = false">
      <section class="settings-dialog" role="dialog" aria-modal="true" aria-labelledby="settings-title">
        <aside class="settings-sidebar"><h2 id="settings-title">Settings</h2><button v-for="section in ['Library', 'Search', 'About']" :key="section" type="button" :class="['settings-nav', { selected: settingsSection === section }]" @click="settingsSection = section">{{ section }}</button></aside>
        <div class="settings-content"><header class="settings-content-header"><h2>{{ settingsSection }}</h2><button class="settings-close" type="button" aria-label="Close settings" @click="settingsOpen = false">×</button></header><template v-if="settingsSection === 'Library'"><div class="folder-box"><div class="folder-title">Selected folders</div><div class="folder-list"><div v-for="(folder, i) in folders" :key="i" :class="['folder-row', { chosen: selected.includes(i), invalid: folder.error, disabled: !folder.enabled }]" @click="folder.enabled && selectFolder(i, $event)"><input v-if="editing === i" v-model="folder.path" class="folder-input" aria-label="Folder path" @click.stop @blur="finishEdit(folder)" @keydown.enter="finishEdit(folder)" @keydown.esc="finishEdit(folder)"><span v-else class="folder-path" :title="folder.path" @dblclick.stop="folder.enabled && (editing = i)">{{ folder.path || 'Double-click to enter a folder path' }}</span><button type="button" class="visibility-button" :aria-label="folder.enabled ? 'Disable folder' : 'Enable folder'" :title="folder.enabled ? 'Disable folder' : 'Enable folder'" @click.stop="folder.enabled = !folder.enabled; saveFolders()"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/><path v-if="!folder.enabled" d="M4 4l16 16"/></svg></button><span v-if="folder.error" class="folder-error" :title="folder.error" :aria-label="folder.error" tabindex="0">!</span><button type="button" role="switch" :aria-checked="folder.recursive" :class="['recursive-toggle', { enabled: folder.recursive }]" :disabled="!folder.enabled" @click.stop="folder.recursive = !folder.recursive; saveFolders()">Recursive</button><button type="button" class="browse" :disabled="!folder.enabled" @click.stop="browse(folder)">Browse</button></div><div v-if="!folders.length" class="folder-empty"><p>No folders added yet.</p><div class="folder-hint"><span>Add a folder path here</span><svg viewBox="0 0 100 64" fill="none" aria-hidden="true"><path d="M5 6C24 0 44 6 50 20C55 31 55 40 55 53M45 43L55 54L65 43" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/></svg></div></div></div><div class="folder-actions"><button type="button" aria-label="Add folder" @click="addFolder">Add</button><button type="button" aria-label="Remove selected folders" :disabled="!selected.length" @click="removeFolders">Remove</button></div></div></template><AiIndexSettings v-else-if="settingsSection === 'Search'" :folders="folders" :scanning="loading" :preferences="aiPreferences" :worker="aiWorker" :scene-worker="sceneWorker" :ocr-worker="ocrWorker" :model-status="modelStatus" :busy-modules="busyModules" :model-progress="modelProgress" :model-error="modelError" @change-model="changeModel" @model-changed="modelChanged" :revision="aiRevision" @reset-scenes="resetSceneIndex" @custom-scenes-changed="customScenesChanged" @toggle-object-pause="aiPreferences.objectPaused = !aiPreferences.objectPaused" @toggle-scene-pause="aiPreferences.scenePaused = !aiPreferences.scenePaused" @reindex="indexAction('reindex_photos')" @retry="indexAction('retry_indexing')" @open-library="settingsSection = 'Library'" /><div v-else class="about-content"><img class="about-photo" :src="aboutPhoto" alt="Duy and a friend"><p><strong>Opsis</strong> is a desktop photo gallery with built-in AI search and basic editing.</p><p>I built this with Tauri, Rust, and Vue for my Year 2 Intro to CS project at VGU. The idea was simple: point it at a messy photo folder, search for specific objects, scenes, or text inside the images, and do quick edits without having to open a separate editor.</p><p>Made on too little sleep and a lot of Monster Energy. Have fun exploring your photos!</p><p class="about-signature">– Duy (Banacumbe27) :))</p></div></div>
      </section>
    </div>

    <aside class="sidebar">
      <div class="brand"><span>opsis</span><span class="brand-dot">.</span></div>
      <nav class="side-nav" aria-label="Main navigation">
        <button :class="['nav-item', { active: view === 'photos' }]" type="button" @click="view = 'photos'"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><rect x="3" y="5" width="18" height="15" rx="2"/><circle cx="9" cy="10" r="1.5"/><path d="m4 18 5-5 3 3 3-4 5 6"/></svg><span>Library</span></button>
        <button :class="['nav-item', { active: view === 'folders' }]" type="button" @click="showFolders"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M3 7.5A1.5 1.5 0 0 1 4.5 6H10l2 2h7.5A1.5 1.5 0 0 1 21 9.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"/></svg><span>Folders</span></button>
        <button :class="['nav-item', { active: view === 'trash' }]" type="button" @click="openTrash"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M4 7h16M10 11v6m4-6v6M6 7l1 13h10l1-13M9 7V4h6v3"/></svg><span>Trash</span></button>
        <button class="nav-item settings-item" type="button" @click="settingsOpen = true"><span class="settings-icon" aria-hidden="true">⚙</span><span>Settings</span></button>
      </nav>
    </aside>

    <main class="main-content">
      <header class="topbar">
        <h1 class="topbar-title">{{ view === 'folders' ? 'Folders' : view === 'trash' ? 'Trash' : 'Library' }}<span>.</span></h1>
        <div ref="activitiesArea" class="activities-area"><div v-if="activityToast && !activitiesOpen" :class="['activity-toast', { error: activityToast.type === 'error' }]" role="status"><span>{{ activityToast.message }}</span><button type="button" aria-label="Dismiss notification" @click="dismissActivity(activityToast.id)">×</button></div><section v-if="activitiesOpen" class="activities-panel" aria-label="Activities"><div class="activities-scroll"><p v-if="!activities.length && !activeTasks.length && !indexTasks.length" class="activities-empty">No activity yet.</p><div v-for="task in activeTasks" :key="`download-${task.id}`" class="activity-task"><div><span>{{ task.label }}</span><span>{{ task.percent != null ? `${task.percent}%` : 'Working…' }}</span></div><progress v-if="task.percent != null" :value="task.percent" max="100"></progress><progress v-else></progress></div><div v-if="indexTasks.length" class="index-group"><button type="button" class="index-group-heading" :aria-expanded="indexingOpen" @click="indexingOpen = !indexingOpen"><span>Indexing</span><span v-if="indexTasks.some(task => task.running)" class="background-badge">{{ indexTasks.filter(task => task.running).length }}</span><svg :class="{ expanded: indexingOpen }" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></button><div v-if="indexingOpen"><div v-for="task in indexTasks" :key="task.module" class="activity-task index-task"><div><span>{{ task.label }}</span><span>{{ task.total ? `${task.indexed} / ${task.total}` : '0 / 0' }}</span><button type="button" :disabled="task.complete && !task.paused" :aria-label="task.complete && !task.paused ? `${task.label} complete` : task.paused ? `Resume ${task.label}` : `Pause ${task.label}`" @click="toggleIndexTask(task.module)">{{ task.complete && !task.paused ? '✓' : task.paused ? '▶' : 'Ⅱ' }}</button><button type="button" :aria-label="`Reindex ${task.label}`" :title="`Reindex ${task.label}`" @click="restartIndexTask(task.module)">↻</button></div><progress :value="task.percent" max="100"></progress><small v-if="task.error" class="activity-error">{{ task.error }}</small></div></div></div><ul v-if="activities.length"><li v-for="item in activities" :key="item.id" :class="{ error: item.type === 'error' }"><span>{{ item.message }}</span><time>{{ item.time.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) }}</time><button type="button" class="activity-dismiss" aria-label="Dismiss notification" @click="dismissActivity(item.id)">×</button></li></ul></div><footer><button type="button" @click="activities = []; unreadActivities = 0" :disabled="!activities.length">Clear</button></footer></section><button type="button" class="activities-button" aria-label="Activities" :aria-expanded="activitiesOpen" @click="toggleActivities"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9"/><path d="M10 20a2 2 0 0 0 4 0"/></svg><span class="activities-label">Activities</span><span v-if="backgroundCount" class="background-badge"><span class="activity-spinner" aria-hidden="true"></span>{{ backgroundCount }}</span><span v-if="unreadActivities" class="activities-badge">{{ unreadActivities }}</span></button><span class="activity-announcement" role="status">{{ activities[0]?.message }}</span></div>
        <SearchSuggestions v-model="query" :selected-tags="selectedTags" @remove-tag="removeTag" @submit="submitSearch" :objects="photoTags" :scenes="sceneTags" :photos="view === 'folders' && trail.length ? folderContents.photos : view === 'trash' ? [] : files" :top-k="aiPreferences.topK" :threshold="aiPreferences.threshold" />
      </header>
      <section v-if="view === 'photos'" class="library">
        <div class="section-heading"><div class="results-heading"><template v-if="selectedTags.length || search.text"><span class="results-title">Results for</span><span v-for="tag in selectedTags" :key="`${tag.type}-${tag.label}`" class="results-tag"><svg v-if="tag.type === 'object'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><path d="M12 2.5 21 7.5v9L12 21.5l-9-5v-9z M3 7.5l9 5 9-5M12 12.5v9"/></svg><svg v-else-if="tag.type === 'scene'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="3" width="19" height="18" rx="3"/><circle cx="16.5" cy="7.5" r="2"/><path d="m3 17 5.4-6.3a1 1 0 0 1 1.5 0l3.1 3.5 1.6-1.7a1 1 0 0 1 1.5 0l4.9 5.5M3 18.5c4-1.5 7-1.2 10 .2s5 1.2 8-.1"/></svg><span class="sr-only">{{ tag.type }}: </span>{{ tag.label }}</span><span v-if="search.text" class="results-query">{{ search.text }}</span></template><span v-else class="results-title">All photos</span><button class="refresh-button" type="button" aria-label="Refresh photos" title="Refresh photos" :disabled="loading" @click="loadPhotos">↻</button><span class="photo-count">{{ filteredPhotos.length }}</span></div><PhotoToolbar :settings="libraryDisplay" @change="libraryDisplay = $event" /></div>
        <p v-if="loading" class="scan-status" role="status"><span class="spinner" aria-hidden="true"></span> Loading photos…</p>
        <p v-if="error" class="notice" role="status">{{ error }}</p>
        <ViewGrid :photos="filteredPhotos" :settings="libraryDisplay" :object-tags="photoTags" :scene-tags="sceneTags" :top-k="aiPreferences.topK" :threshold="aiPreferences.threshold" @search-tag="submitSearch" @photos-changed="loadPhotos" @activity="addActivity" />
        <p v-if="!folders.some(f => f.enabled && f.path.trim()) && !loading && !error" class="empty">No folders selected. <button type="button" class="empty-link" @click="settingsSection = 'Library'; settingsOpen = true">Choose folders</button> to display your photos.</p>
        <p v-else-if="!loading && !filteredPhotos.length && (search.text || selectedTags.length)" class="empty">No photos match your search.</p>
      </section>
      <section v-else-if="view === 'trash'" class="library">
        <div class="section-heading"><div><span class="section-title">Trash</span><span class="photo-count">{{ filteredTrash.length }}</span></div><PhotoToolbar :settings="libraryDisplay" @change="libraryDisplay = $event" /></div>
        <p v-if="trashLoading" class="scan-status" role="status">Loading Trash…</p>
        <div v-else-if="trashError" role="status"><p class="notice">{{ trashError }}</p><div class="trash-error-actions"><button v-if="trashError.startsWith('macOS denied access to Trash.')" class="load-button" type="button" @click="openTrashSettings">Open Full Disk Access settings</button><button class="load-button" type="button" @click="openTrash">Try again</button></div><p v-if="trashSettingsError" class="notice">{{ trashSettingsError }}</p></div>
        <template v-else><ViewGrid :photos="filteredTrash" :settings="libraryDisplay" read-only /><p v-if="!filteredTrash.length" class="empty">{{ search.text || selectedTags.length ? 'No photos match your search.' : 'No photos found in Trash.' }}</p></template>
      </section>
      <section v-else class="library">
        <div class="folder-refresh"><button class="refresh-button" type="button" aria-label="Refresh folders and photos" title="Refresh folders and photos" :disabled="loading || folderLoading" @click="loadPhotos(); if (trail.length) loadFolder()">↻</button></div>
        <template v-if="!trail.length">
          <p v-if="!folders.some(f => f.enabled && f.path.trim())" class="empty">No folders added yet. <button type="button" class="empty-link" @click="settingsSection = 'Library'; settingsOpen = true">Add one in Settings</button>.</p>
          <div class="folder-cards"><button v-for="folder in folders.filter(f => f.enabled && f.path.trim())" :key="folder.path" class="folder-card" :title="folder.path" @click="openFolder({ path: folder.path, name: folder.path.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || folder.path })"><div class="folder-cover"><img v-if="folderPreview(folder.path)" :src="convertFileSrc(folderPreview(folder.path).cover)" alt="" loading="lazy"><svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg></div><strong>{{ folder.path.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || folder.path }}</strong><small v-if="folderPreview(folder.path)">{{ folderPreview(folder.path).count }} photos in library</small><small v-if="folder.error">{{ folder.error }}</small></button></div>
        </template>
        <template v-else>
          <nav class="folder-breadcrumb" aria-label="Folder path"><button aria-label="Folders" @click="trail = []">~</button><template v-for="(part, i) in trail" :key="part.path"><span>/</span><button @click="trail = trail.slice(0, i + 1)">{{ part.name }}</button></template><span v-if="!folderLoading && !folderError" class="photo-count">{{ folderPhotos.length }}</span></nav>
          <p v-if="folderError" class="notice" role="status">Could not open folder: {{ folderError }}</p><p v-else-if="folderContents.skipped" class="notice">Some subfolders could not be accessed ({{ folderContents.skipped }} skipped).</p>
          <p v-if="folderLoading">Loading folder…</p>
          <template v-else><details v-if="sortedFolders.length" class="subfolders"><summary>Subfolders <span class="photo-count">{{ sortedFolders.length }}</span></summary><div class="folder-cards"><button v-for="folder in sortedFolders" :key="folder.path" class="folder-card" :title="folder.path" @click="openFolder(folder)"><div class="folder-cover"><img v-if="folderPreview(folder.path)" :src="convertFileSrc(folderPreview(folder.path).cover)" alt="" loading="lazy"><svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg></div><strong>{{ folder.name }}</strong><small v-if="folderPreview(folder.path)">{{ folderPreview(folder.path).count }} photos in library</small></button></div></details><button type="button" :class="['subfolder-toggle', { selected: includeSubfolders }]" :aria-pressed="includeSubfolders" @click="includeSubfolders = !includeSubfolders"><span class="toggle-check">✓</span> Include photos from subfolders</button><div class="section-heading folder-photo-toolbar"><div v-if="selectedTags.length || search.text" class="results-heading"><template v-if="selectedTags.length || search.text"><span class="results-title">Results for</span><span v-for="tag in selectedTags" :key="`${tag.type}-${tag.label}`" class="results-tag"><svg v-if="tag.type === 'object'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><path d="M12 2.5 21 7.5v9L12 21.5l-9-5v-9z M3 7.5l9 5 9-5M12 12.5v9"/></svg><svg v-else-if="tag.type === 'scene'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="3" width="19" height="18" rx="3"/><circle cx="16.5" cy="7.5" r="2"/><path d="m3 17 5.4-6.3a1 1 0 0 1 1.5 0l3.1 3.5 1.6-1.7a1 1 0 0 1 1.5 0l4.9 5.5M3 18.5c4-1.5 7-1.2 10 .2s5 1.2 8-.1"/></svg><span class="sr-only">{{ tag.type }}: </span>{{ tag.label }}</span><span v-if="search.text" class="results-query">{{ search.text }}</span></template></div><PhotoToolbar :settings="folderDisplay" @change="folderDisplay = $event" /></div><ViewGrid :photos="folderPhotos" :settings="folderDisplay" :object-tags="photoTags" :scene-tags="sceneTags" :top-k="aiPreferences.topK" :threshold="aiPreferences.threshold" @search-tag="submitSearch" @photos-changed="loadPhotos(); loadFolder()" @activity="addActivity" /><p v-if="!folderPhotos.length && !folderError" class="empty">{{ search.text || selectedTags.length ? 'No photos match your search.' : 'No photos in this folder.' }}</p></template>
        </template>
      </section>
    </main>
  </div>
</template>

<style>


@import url('https://fonts.googleapis.com/css2?family=DM+Sans:wght@400;500;600;700&family=Manrope:wght@400;500;600;700;800&display=swap');
.index-group-heading{display:flex;align-items:center;gap:8px;width:100%;padding:12px 14px;border:0;background:transparent;color:#e4ede6;font:inherit;font-size:13px;text-align:left;cursor:pointer}.index-group-heading>span:first-child{flex:1}.index-group-heading svg{width:16px;height:16px;transition:transform .15s}.index-group-heading svg.expanded{transform:rotate(90deg)}.activity-dismiss,.activity-toast button{border:0;background:transparent;color:inherit;font-size:18px;line-height:1;cursor:pointer;padding:0 3px;flex:none}.activity-toast{display:flex;align-items:center;gap:12px}.activity-toast>span{flex:1}.activity-toast{position:absolute;right:0;top:calc(100% + 10px);width:max-content;max-width:min(320px,calc(100vw - 36px));padding:11px 14px;border:1px solid #506255;border-radius:8px;background:#29372c;color:#e4eee6;box-shadow:0 10px 30px #0008;font-size:12px;overflow-wrap:anywhere}.activity-toast.error{border-color:#a65a61;color:#ffd7da}.background-badge{display:flex;align-items:center;gap:5px;padding:2px 6px;border-radius:10px;background:#e5c66b;color:#342c0e;font-size:11px}.activity-spinner{width:10px;height:10px;border:2px solid #78651f;border-top-color:transparent;border-radius:50%;animation:activity-spin .8s linear infinite}@keyframes activity-spin{to{transform:rotate(360deg)}}@media(prefers-reduced-motion:reduce){.activity-spinner{animation:none}}.activities-scroll{overflow-y:auto;min-height:0}.activities-panel footer{padding:9px 14px;border-top:1px solid #39433b;text-align:right}.activities-panel footer button{border:0;background:transparent;color:#a9c4ae;cursor:pointer}.activities-panel footer button:disabled{opacity:.4}.index-task button{border:0;background:transparent;color:#c8d9cc;cursor:pointer;font-size:16px;padding:0 4px}.index-task button:disabled{opacity:.45;cursor:default}.activity-error{display:block;color:#f2a9b3;margin-top:5px}.activity-task{padding:12px 14px;border-bottom:1px solid #39433b;font-size:12px}.activity-task>div{display:flex;justify-content:space-between;gap:10px}.activity-task progress{display:block;width:100%;height:6px;margin-top:8px;accent-color:#9fc7af}.activities-area{position:relative;z-index:20;flex:none;margin-left:auto}.topbar .search-container{margin-left:0}.activities-button{display:flex;align-items:center;gap:10px;padding:10px 12px;border:1px solid #465149;border-radius:8px;background:#222a24;color:#dce8df;cursor:pointer;font:inherit;font-size:13px}.activities-button svg{width:18px;height:18px}.activities-badge{padding:2px 6px;border-radius:10px;background:#9fc7af;color:#17231a;font-size:11px}.activities-panel{position:absolute;top:calc(100% + 10px);right:0;width:min(320px,calc(100vw - 36px));max-height:360px;display:flex;flex-direction:column;border:1px solid #465149;border-radius:10px;background:#202521;box-shadow:0 12px 35px #0009;color:#e7ede8}.activities-panel header{display:flex;align-items:center;justify-content:space-between;padding:14px;border-bottom:1px solid #39433b}.activities-panel h2{font-size:14px;margin:0}.activities-panel header button{border:0;background:transparent;color:#a9c4ae;cursor:pointer}.activities-panel header button:disabled{opacity:.4;cursor:default}.activities-panel ul{overflow-y:auto;list-style:none;margin:0;padding:0}.activities-panel li{display:flex;justify-content:space-between;gap:12px;padding:12px 14px;border-bottom:1px solid #343d35;font-size:12px;overflow-wrap:anywhere}.activities-panel li.error{color:#f2a9b3}.activities-panel time{color:#9aa99d;white-space:nowrap;font-size:11px}.activities-empty{padding:16px;margin:0;color:#aab8ad;font-size:12px}.activity-announcement{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)}@media(max-width:700px){.activities-button .activities-label{display:none}.activities-area{left:auto;bottom:auto}}
.about-photo{display:block;width:100%;max-height:300px;object-fit:cover;border-radius:10px;margin-bottom:24px}.about-content{max-width:620px;padding:8px 0 28px}.settings-content .about-content p{margin:0 0 18px;color:#c4d0c6;font-size:14px;line-height:1.75}.about-content strong{color:#edf4ee}.settings-content .about-content .about-signature{margin-top:24px;color:#a9ceb2;font-weight:600}

.refresh-button{display:inline-grid;place-items:center;width:34px;height:34px;border:1px solid #465049;border-radius:7px;background:#222a24;color:#c8dfcd;font-size:22px;line-height:1;cursor:pointer}.refresh-button:hover{background:#35463a}.refresh-button:disabled{opacity:.5;cursor:wait}.folder-refresh{display:flex;justify-content:flex-start;margin-bottom:18px}


.results-heading{display:flex;align-items:center;flex-wrap:wrap;gap:8px;min-width:0}.results-title,.results-query{font-size:20px;font-weight:700;color:#edf1ed}.results-query{overflow-wrap:anywhere}.results-tag{display:inline-flex;align-items:center;gap:6px;padding:5px 9px;border:1px solid #829f89;border-radius:5px;background:#34463a;color:#e2eee5;font-size:14px;font-weight:600}.results-tag svg{width:17px;height:17px;flex:none}.results-tag .sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}.results-heading .photo-count{margin-left:2px}
.scan-status{display:flex;align-items:center;gap:10px;color:#aeb5af;font-size:13px}.spinner{width:16px;height:16px;border:2px solid #465047;border-top-color:#9fc7af;border-radius:50%;animation:spin .8s linear infinite}@keyframes spin{to{transform:rotate(360deg)}}@media(prefers-reduced-motion:reduce){.spinner{animation-duration:2s}}
.section-heading.folder-photo-toolbar{justify-content:flex-end}.folder-photo-toolbar .photo-toolbar{margin-left:auto}.folder-heading,.folder-tools{display:flex;align-items:center;justify-content:space-between;gap:16px;flex-wrap:wrap}.folder-heading{margin-bottom:30px}.folder-breadcrumb{font-size:20px;font-weight:700;display:flex;gap:10px;align-items:center;flex-wrap:wrap;color:#909990;margin-bottom:30px}.folder-breadcrumb button{border:0;background:none;color:#d3ebd9;cursor:pointer;font:inherit;padding:0}.subfolders summary{display:flex;align-items:center;gap:4px;margin-bottom:16px;color:#e5ece6;font-weight:700;font-size:15px;cursor:pointer;list-style:none}.subfolders summary::-webkit-details-marker{display:none}.subfolders summary::before{content:"›";display:inline-block;font-size:22px;color:#a8cbb0;transition:transform .15s}.subfolders[open] summary::before{transform:rotate(90deg)}.subfolders summary:focus-visible{outline:2px solid #9fc7af;outline-offset:4px}.subfolder-toggle{display:inline-flex;align-items:center;gap:9px;margin:-15px 0 26px;padding:9px 13px;border:1px solid #444;background:#080908;color:#bfc4bf;border-radius:7px;cursor:pointer;font:inherit;font-size:13px}.subfolder-toggle .toggle-check{display:inline-grid;place-items:center;width:18px;height:18px;border:1px solid #656b65;border-radius:4px;color:transparent}.subfolder-toggle.selected{border-color:#71947b;background:#31503b;color:#e5eee6}.subfolder-toggle.selected .toggle-check{background:#83bc91;border-color:#83bc91;color:#172219}.folder-tools{justify-content:flex-start;margin-bottom:24px;color:#c5ccc6;font-size:13px}.folder-tools select{background:#262b28;color:#eee;border:1px solid #555;border-radius:5px;padding:7px}.folder-cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(170px,1fr));gap:10px;margin-bottom:30px}.folder-card{display:flex;flex-direction:column;align-items:flex-start;gap:8px;text-align:left;background:#252925;color:#e7eae7;border:1px solid #393f39;border-radius:8px;padding:16px;cursor:pointer;min-width:0}.folder-card:hover{background:#303b32}.folder-cover{width:100%;aspect-ratio:1.45;display:grid;place-items:center;background:#19201b;border-radius:5px;overflow:hidden}.folder-cover img{width:100%;height:100%;object-fit:cover}.folder-cover svg{width:42px;height:42px;color:#94ad9a}.folder-card:focus-visible{outline:2px solid #9fc7af;outline-offset:2px}.folder-card strong,.folder-card small{max-width:100%;overflow:hidden;text-overflow:ellipsis}.folder-card small{color:#a7b3a9;white-space:nowrap}
.folder-row.disabled .folder-path,.folder-row.disabled .folder-input,.folder-row.disabled .recursive-toggle,.folder-row.disabled .browse{opacity:.4}.folder-row.disabled .folder-path{pointer-events:none}.folder-row.disabled .folder-error{pointer-events:none}.folder-row.disabled .recursive-toggle:disabled,.folder-row.disabled .browse:disabled{cursor:not-allowed}.visibility-button{display:grid;place-items:center;border:0;background:transparent;color:#bfc9c1;cursor:pointer;padding:4px;flex:none}.visibility-button svg{width:18px;height:18px}.folder-box{border:1px solid #464a47;border-radius:9px;overflow:hidden}.folder-title{padding:12px 14px;font-size:13px;font-weight:700;background:#292c29}.folder-list{position:relative;height:200px;overflow:auto;background:#202220}.folder-row{display:flex;align-items:center;gap:8px;min-height:42px;padding:5px 9px;background:#222522;font-size:12px}.folder-row:nth-child(even){background:#2b2e2b}.folder-row.invalid{background:#503039}.folder-row.chosen{outline:1px solid #9bbba4;outline-offset:-1px;background:#3a5142}.folder-row.invalid.chosen{background:#664047}.folder-path,.folder-input{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.folder-path{cursor:default}.folder-input{color:#eee;background:#161816;border:1px solid #87ad94;border-radius:3px;padding:5px}.folder-error{color:#ffb6bd;border:1px solid #e3939a;border-radius:50%;width:17px;height:17px;text-align:center;flex:none}.recursive-toggle{display:flex;align-items:center;gap:8px;padding:7px 10px;border:1px solid #505650;border-radius:6px;background:#292d29;color:#c3c6c3;white-space:nowrap;cursor:pointer;font:inherit;font-size:13px;font-weight:600}.recursive-toggle.enabled{border-color:#72927c;background:#344139;color:#9fc7af}.recursive-toggle:not(.enabled){border-color:#84545a;background:#452f32;color:#e4a9ae}.browse,.folder-actions button{border:1px solid #555b56;background:#343834;color:#eee;border-radius:4px;cursor:pointer;padding:5px 8px;font-size:12px}.folder-empty{height:100%;position:relative;display:flex;justify-content:center;align-items:center}.folder-empty p{margin:0;color:#aab3ab;font-size:13px}.folder-hint{position:absolute;right:40px;bottom:3px;display:flex;align-items:center;gap:4px;color:#a8cbb0;font-family:inherit;font-size:13px}.folder-hint svg{width:68px;height:43px;overflow:visible}.folder-actions{display:flex;justify-content:flex-end;gap:5px;padding:7px;background:#191b19}.folder-actions button{font-size:12px;line-height:20px;padding:2px 12px}.folder-actions button:disabled{opacity:.4;cursor:default}.settings-content{min-width:0}

.empty-link{border:0;padding:0;background:none;color:#9fc7af;font:inherit;cursor:pointer;text-decoration:underline;text-underline-offset:3px}.empty-link:hover{color:#d2ecda}
.settings-overlay{position:fixed;inset:0;z-index:10;display:grid;place-items:center;background:rgba(0,0,0,.65);padding:24px}.settings-dialog{width:min(720px,100%);min-height:430px;display:flex;background:#1d1e1d;border:1px solid #393d3a;border-radius:14px;box-shadow:0 20px 80px #0009;overflow:hidden}.settings-sidebar{width:200px;flex:none;background:#161716;padding:28px 14px}.settings-sidebar h2{font-size:18px;margin:0 12px 28px}.settings-nav{display:block;width:100%;text-align:left;border:0;border-radius:7px;padding:12px;color:#b9bdb9;background:transparent;cursor:pointer;font:inherit;font-size:14px}.settings-nav:hover,.settings-nav.selected{background:#303732;color:#c2dfcb}.settings-content{position:relative;flex:1;padding:0 36px;overflow-y:auto}.settings-content-header{position:sticky;top:0;z-index:3;display:flex;align-items:center;justify-content:flex-start;height:76px;min-height:76px;margin:0 -36px 20px;padding:0 36px;background:#1d1e1d;border-bottom:1px solid #333734}.settings-content-header h2{font-size:25px;margin:0;position:static;transform:none;white-space:nowrap}.settings-content h2{font-size:25px;margin:0 0 16px}.settings-content .settings-content-header h2{margin:0;line-height:1.2}.settings-content p{font-size:14px;color:#929692}.settings-close{position:absolute;right:36px;flex:none;width:34px;height:34px;border:0;border-radius:50%;background:#303330;color:#ddd;font-size:24px;line-height:1;cursor:pointer}.settings-close:hover{background:#444a45}

:root{font-family:'DM Sans',sans-serif;color:#f1f1ef;background:#171717;font-synthesis:none}*{box-sizing:border-box}body{margin:0}button,input{font:inherit}.app-shell{min-height:100vh;display:flex}.app-shell.settings-open{height:100vh;overflow:hidden}.app-shell.settings-open .main-content{overflow:hidden}.app-shell.settings-open .library{overflow-y:hidden}.sidebar{width:230px;flex:none;background:#101010;border-right:1px solid #2a2a2a;padding:34px 18px 24px;display:flex;flex-direction:column;position:sticky;top:0;height:100vh}.brand{font-family:Manrope,sans-serif;font-weight:800;font-size:34px;letter-spacing:-1.7px;display:flex;align-items:center;padding:0 12px;margin-bottom:72px}.brand-mark{font-size:25px;color:#90b4a0;margin-right:10px;letter-spacing:0}.brand-dot,h1 span{color:#9fc7af}.sidebar-label,.eyebrow,.section-meta,.sidebar-footer,.gallery-footer{font-size:10px;font-weight:700;letter-spacing:.15em;color:#747773}.sidebar-label{padding:0 12px;margin-bottom:16px}.side-nav{display:flex;flex-direction:column;gap:5px}.nav-item{width:100%;border:0;background:transparent;color:#c4c7c4;text-align:left;cursor:pointer;height:46px;display:flex;align-items:center;gap:13px;padding:0 13px;border-radius:8px;font-size:14px;font-weight:600}.nav-item svg{width:19px;height:19px}.nav-item.active{background:#262b28;color:#9fc7af}.settings-item{margin-top:auto}.settings-icon{width:19px;flex:none;text-align:center;font-size:21px;line-height:1}.sidebar-note{margin:35px 12px;color:#777b77;font-size:13px;line-height:1.7}.sidebar-footer{margin-top:auto;padding:0 12px;font-size:9px;letter-spacing:.1em;white-space:nowrap}.status-dot{display:inline-block;width:6px;height:6px;border-radius:50%;background:#8eaf99;margin-right:7px;vertical-align:middle}.main-content{min-width:0;flex:1}.topbar{position:sticky;top:0;z-index:5;background:#171717;height:88px;display:flex;align-items:center;justify-content:flex-end;padding:0 48px;border-bottom:1px solid #2b2b2b;gap:20px}.breadcrumb{font-size:11px;letter-spacing:.12em;color:#767a76;font-weight:700;white-space:nowrap}.breadcrumb-slash{color:#484b48;margin:0 13px}.breadcrumb strong{color:#d4d6d3;letter-spacing:0;font-size:13px}.topbar-title{font-family:Manrope,sans-serif;font-weight:800;font-size:30px;letter-spacing:-.04em;margin:0;color:#e5e8e5}.topbar-title span{color:#9fc7af}.search-box{margin-left:auto;width:300px;height:43px;border:1px solid #4b504d;background:#111;border-radius:24px;display:flex;align-items:center;gap:10px;padding:0 15px;color:#9a9e9b;transition:border-color .2s,box-shadow .2s}.search-box:focus-within{border-color:#72a9c9;box-shadow:0 0 0 3px #2c6383}.search-box svg{width:19px;height:19px;flex:none}.search-box input{min-width:0;flex:1;border:0;outline:0;background:transparent;color:#eee;font-size:14px}.search-box input::placeholder{color:#929593}.search-hint{font-size:10px;color:#777;border:1px solid #414441;border-radius:4px;padding:2px 5px;white-space:nowrap}.library{padding:58px 48px 28px;max-width:1800px;margin:auto}.library-heading{display:flex;align-items:end;justify-content:space-between;gap:24px;margin-bottom:60px}.eyebrow{color:#91ad99;margin:0 0 17px}h1{font-family:Manrope,sans-serif;font-weight:600;font-size:clamp(42px,5vw,64px);letter-spacing:-.055em;line-height:1;margin:0}.subtitle{font-size:14px;color:#929692;margin:17px 0 0}.load-button{border:1px solid #535a54;background:transparent;color:#e7eae7;border-radius:7px;padding:11px 15px;font-size:12px;font-weight:700;cursor:pointer;white-space:nowrap}.load-button:hover{background:#292f2a}.load-button:disabled{opacity:.6;cursor:wait}.load-button span{font-size:17px;vertical-align:-1px;margin-right:5px}.section-heading{display:flex;justify-content:space-between;align-items:center;margin-bottom:17px}.section-title{font-size:14px;font-weight:700}.photo-count{font-size:11px;color:#a5aaa5;background:#303330;border-radius:20px;padding:3px 8px;margin-left:10px}.section-meta{font-size:9px}.notice{color:#d2b99a;font-size:13px}.empty{padding:60px 0;color:#999;text-align:center}.gallery-footer{display:flex;justify-content:space-between;margin-top:36px;font-size:9px;color:#656965}@media(max-width:700px){.sidebar{width:68px;padding:28px 10px}.brand{padding:0;justify-content:center;margin-bottom:60px}.brand-mark{margin:0}.brand>span,.sidebar-label,.nav-item span:not(.settings-icon),.sidebar-note,.sidebar-footer{display:none}.nav-item{justify-content:center;padding:0}.side-nav{flex:1}.topbar{height:72px;padding:0 20px}.breadcrumb{display:none}.topbar-title span{color:#9fc7af}.search-box{margin-left:auto;width:min(100%,300px)}.library{padding:42px 20px 24px}.library-heading{margin-bottom:42px}.subtitle{max-width:200px;line-height:1.5}.section-meta{display:none}}@media(max-width:420px){.library-heading{align-items:start;flex-direction:column}.load-button{margin-top:4px}}
.settings-dialog{max-height:calc(100vh - 48px)}.settings-content{overflow-y:auto}.trash-error-actions{display:flex;flex-wrap:wrap;gap:10px}.section-heading{gap:24px;flex-wrap:wrap;row-gap:16px}.section-heading>div:first-child{white-space:nowrap;flex-shrink:0}.photo-breadcrumb{margin:0;min-width:0}.photo-breadcrumb .photo-count{margin-left:2px}@media(max-width:850px){.section-heading{align-items:flex-start}.section-heading .photo-toolbar{margin-left:auto}}@media(max-width:600px){.section-heading{flex-direction:column}.section-heading .photo-toolbar{margin-left:0}}
</style>
