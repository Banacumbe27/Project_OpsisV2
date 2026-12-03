<script setup>
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { confirm } from '@tauri-apps/plugin-dialog'
import { onMounted, onBeforeUnmount } from 'vue'
import IndexProgress from './IndexProgress.vue'
import ModelInfoCard from './ModelInfoCard.vue'
import SceneClasses from './SceneClasses.vue'
import objectLabels from '../src-tauri/models/labels.json'
import scenePrompts from '../src-tauri/models/scene-prompts.json'
import { modelEnabled, foldersForModel } from './aiFolderSettings'

const props = defineProps({ folders: { type: Array, required: true }, scanning: Boolean, preferences: { type: Object, required: true }, worker: { type: Object, required: true }, sceneWorker: { type: Object, required: true }, ocrWorker: { type: Object, required: true }, modelStatus: { type: Object, required: true }, revision: Number })
const emit = defineEmits(['open-library', 'toggle-object-pause', 'toggle-scene-pause', 'reindex', 'retry', 'reset-scenes', 'custom-scenes-changed', 'model-changed'])
const preferences = computed(() => props.preferences)
const busyModules = ref({})
const modelProgress = ref({})
const modelError = ref('')
let stopModelProgress
onMounted(async () => { stopModelProgress = await listen('model-download-progress', event => { if (busyModules.value[event.payload.module] === 'install') modelProgress.value = { ...modelProgress.value, [event.payload.module]: Math.round(event.payload.downloaded / event.payload.total * 100) } }) })
onBeforeUnmount(() => stopModelProgress?.())
async function changeModel(module, install) {
  if (busyModules.value[module]) return
  if (!install) {
    const name = { object: 'YOLO11n Objects365', scene: 'TinyCLIP 8M', text: 'PP-OCRv6 Small' }[module]
    const accepted = await confirm(`Uninstall ${name}? Existing indexing data will be kept.`, { title: `Uninstall ${name}`, kind: 'warning', okLabel: 'Uninstall', cancelLabel: 'Cancel' })
    if (!accepted) return
  }
  busyModules.value = { ...busyModules.value, [module]: install ? 'install' : 'remove' }; modelProgress.value = { ...modelProgress.value, [module]: 0 }; modelError.value = '' 
  try {
    if (!install) { if (module === 'object') preferences.value.objectPaused = true; else if (module === 'scene') preferences.value.scenePaused = true; else preferences.value.ocrEnabled = false }
    await invoke(install ? 'install_model' : 'remove_model', { module })
    const status = await invoke('model_status')
    emit('model-changed', status)
  } catch (error) { modelError.value = String(error) }
  finally { const next = { ...busyModules.value }; delete next[module]; busyModules.value = next }
}
const objectOpen = ref(false)
const sceneOpen = ref(false)
const ocrOpen = ref(false)
const ocrCounts = ref(null)
const ocrFolders = computed(() => props.folders.filter(f => f.enabled && f.path.trim() && !f.error).map(f => ({ path: f.path, recursive: f.recursive !== false })))
const ocrComplete = computed(() => ocrCounts.value && ocrCounts.value.indexed > 0 && !ocrCounts.value.pending && !ocrCounts.value.failed && !props.ocrWorker.running && !props.ocrWorker.error && !props.scanning)
let ocrRequest = 0
watch(() => [JSON.stringify(ocrFolders.value), props.revision], async () => { const id = ++ocrRequest; try { const result = await invoke("ocr_counts", { folders: ocrFolders.value }); if (id === ocrRequest) ocrCounts.value = result } catch (e) { if (id === ocrRequest) ocrCounts.value = null } }, { immediate: true })
async function reindexText() { try { await invoke("reindex_ocr", { folders: ocrFolders.value }); ocrCounts.value = await invoke("ocr_counts", { folders: ocrFolders.value }); await invoke("configure_ocr", { folders: ocrFolders.value, enabled: preferences.value.ocrEnabled }) } catch (e) { textError.value = String(e) } }
const textError = ref("")
const visibleFolders = computed(() => props.folders.filter(folder => folder.path.trim()))
const objectFolders = computed(() => foldersForModel(props.folders, preferences.value, 'object'))
const sceneFolders = computed(() => foldersForModel(props.folders, preferences.value, 'scene'))
function setFolderModel(path, model, enabled) {
  const existing = preferences.value.folderModels[path] || {}
  preferences.value.folderModels = { ...preferences.value.folderModels, [path]: { ...existing, [model]: enabled } }
}
const customSceneLabels = ref([])
const sceneLabels = computed(() => [...scenePrompts.labels, ...customSceneLabels.value.filter(label => !scenePrompts.labels.some(builtin => builtin.toLowerCase() === label.toLowerCase()))])
invoke('custom_scenes').then(scenes => { customSceneLabels.value = scenes.map(scene => scene.label) }).catch(() => {})
const sceneCounts = ref(null)
const counts = ref(null)
const objectComplete = computed(() => !!counts.value && objectFolders.value.length > 0 && counts.value.indexed > 0 && counts.value.pending === 0 && counts.value.failed === 0 && !props.worker.running && !props.worker.error && !props.scanning)
const sceneComplete = computed(() => !!sceneCounts.value && sceneFolders.value.length > 0 && sceneCounts.value.indexed > 0 && sceneCounts.value.pending === 0 && sceneCounts.value.failed === 0 && !props.sceneWorker.running && !props.sceneWorker.error && !props.scanning)
const countsError = ref('')
const failures = ref([])
const showFailures = ref(false)
const failureError = ref('')
const sceneFailures = ref([])
const showSceneFailures = ref(false)
const sceneFailureError = ref('')
let requestId = 0
watch(() => [JSON.stringify(objectFolders.value), JSON.stringify(sceneFolders.value), props.scanning, props.revision], async ([foldersJson, sceneFoldersJson]) => {
  const id = ++requestId
  countsError.value = ''
  try {
    const [result, sceneResult] = await Promise.all([invoke('indexing_counts', { folders: JSON.parse(foldersJson) }), invoke('scene_counts', { folders: JSON.parse(sceneFoldersJson) })])
    if (id === requestId) sceneCounts.value = sceneResult
    if (id === requestId && showSceneFailures.value && sceneResult.failed) { const details = await invoke('failed_scenes', { folders: JSON.parse(sceneFoldersJson) }); if (id === requestId) sceneFailures.value = details }
    if (id === requestId) counts.value = result
    if (id === requestId && showFailures.value && result.failed) { const details = await invoke('failed_indexing', { folders: JSON.parse(foldersJson) }); if (id === requestId) failures.value = details }
  } catch (error) { if (id === requestId) { counts.value = null; countsError.value = String(error) } }
}, { immediate: true })
async function toggleSceneFailures() {
  showSceneFailures.value = !showSceneFailures.value
  if (!showSceneFailures.value) return
  sceneFailureError.value = ''
  try { sceneFailures.value = await invoke('failed_scenes', { folders: sceneFolders.value }) }
  catch (e) { sceneFailureError.value = String(e) }
}
async function toggleFailures() {
  showFailures.value = !showFailures.value
  if (!showFailures.value) return
  failureError.value = ''
  try { failures.value = await invoke('failed_indexing', { folders: objectFolders.value }) }
  catch (error) { failureError.value = String(error) }
}
</script>

<template>
  <section class="ai-settings">
    <p v-if="modelError" role="alert" class="help">{{ modelError }}</p><div class="ai-block model-row"><h4>Processing device</h4><select v-model="preferences.device" aria-label="Processing device"><option value="auto">Auto</option><option value="gpu">GPU</option><option value="cpu">CPU</option></select></div><p v-if="worker.error || sceneWorker.error" class="help" role="alert">{{ worker.error || sceneWorker.error }}</p><div class="index-folders">
      <table><thead><tr><th scope="col">Folder</th><th scope="col">Scene</th><th scope="col">Object</th></tr></thead>
        <tbody><tr v-for="(folder, i) in visibleFolders" :key="`${folder.path}-${i}`" :class="{ 'folder-disabled': !folder.enabled }"><td :title="folder.path"><span class="folder-name">{{ folder.path }}</span><small v-if="folder.error && folder.enabled">Unavailable</small></td><td><input type="checkbox" :checked="folder.enabled && modelEnabled(preferences, folder.path, 'scene')" :disabled="!folder.enabled" :aria-label="`Index scenes in ${folder.path}`" @change="setFolderModel(folder.path, 'scene', $event.target.checked)"></td><td><input type="checkbox" :checked="folder.enabled && modelEnabled(preferences, folder.path, 'object')" :disabled="!folder.enabled" :aria-label="`Index objects in ${folder.path}`" @change="setFolderModel(folder.path, 'object', $event.target.checked)"></td></tr></tbody>
      </table><p v-if="!visibleFolders.length" class="empty-folders">Add a folder in <button class="library-link" type="button" @click="emit('open-library')">Library settings</button>.</p>
    </div>
    <section class="model-section"><div :class="['model-header', { 'model-unavailable': !modelStatus.object }]"><span class="model-name">Object Indexing</span><IndexProgress compact :counts="counts" :enabled="preferences.objectEnabled" :paused="preferences.objectPaused" :running="worker.running" :scanning="scanning" :error="worker.error || countsError" :folders="objectFolders.length" /><button type="button" class="pause-button" :disabled="!modelStatus.object || (objectComplete && !preferences.objectPaused)" :aria-label="objectComplete && !preferences.objectPaused ? 'Object indexing complete' : preferences.objectPaused ? 'Resume object indexing' : 'Pause object indexing'" :title="objectComplete && !preferences.objectPaused ? null : preferences.objectPaused ? 'Resume object indexing' : 'Pause object indexing'" @click="emit('toggle-object-pause')"><svg v-if="objectComplete && !preferences.objectPaused" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12 4 4L19 6"/></svg><svg v-else-if="preferences.objectPaused" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15L19 12z"/></svg><svg v-else viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 5h4v14H6zm8 0h4v14h-4z"/></svg></button><button type="button" class="pause-button reindex-button" :disabled="!modelStatus.object || !objectFolders.length" aria-label="Reindex object photos" title="Reindex object photos" @click="emit('reindex')"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><button type="button" class="expand-button" :aria-expanded="objectOpen" aria-controls="object-settings" aria-label="Toggle object settings" @click="objectOpen = !objectOpen"><svg :class="['chevron', { rotated: objectOpen }]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></button></div><div v-show="objectOpen" id="object-settings" class="model-content">
    <ModelInfoCard name="YOLO11n Objects365" parameters="≈ 2.77 million" size="10.7 MiB" :installed="modelStatus.object" :busy="!!busyModules.object" :operation="busyModules.object || ''" :progress="modelProgress.object || 0" @toggle="changeModel('object', !modelStatus.object)" />
    <div class="ai-block confidence-settings"><h4>Model settings</h4><label for="object-confidence">Confidence threshold</label><div class="confidence-controls"><input id="object-confidence" type="range" min="0" max="1" step="0.01" :value="preferences.objectConfidence" @input="preferences.objectConfidence = Number($event.target.value)"><input type="number" min="0" max="1" step="0.01" :value="preferences.objectConfidence" aria-label="Confidence threshold value" @change="preferences.objectConfidence = $event.target.value === '' ? 0.25 : Math.max(0, Math.min(1, Number($event.target.value)))"></div><button type="button" @click="preferences.objectConfidence = 0.25">Use recommended</button><p class="help">Reindex photos to apply changes to existing tags.</p></div>
    <details class="ai-block supported-objects"><summary>Supported objects <svg class="settings-chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></summary><div class="object-labels" role="list" aria-label="Supported object classes" tabindex="0"><span v-for="(label, index) in objectLabels" :key="index" class="object-label" role="listitem">{{ label }}</span></div></details>

    </div></section>
    <section class="model-section"><div :class="['model-header', { 'model-unavailable': !modelStatus.scene }]"><span class="model-name">Scene Indexing</span><IndexProgress compact :counts="sceneCounts" :enabled="preferences.sceneEnabled" :paused="preferences.scenePaused" :running="sceneWorker.running" :scanning="scanning" :error="sceneWorker.error || countsError" :folders="sceneFolders.length" /><button type="button" class="pause-button" :disabled="!modelStatus.scene || (sceneComplete && !preferences.scenePaused)" :aria-label="sceneComplete && !preferences.scenePaused ? 'Scene indexing complete' : preferences.scenePaused ? 'Resume scene indexing' : 'Pause scene indexing'" :title="sceneComplete && !preferences.scenePaused ? null : preferences.scenePaused ? 'Resume scene indexing' : 'Pause scene indexing'" @click="emit('toggle-scene-pause')"><svg v-if="sceneComplete && !preferences.scenePaused" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12 4 4L19 6"/></svg><svg v-else-if="preferences.scenePaused" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15L19 12z"/></svg><svg v-else viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 5h4v14H6zm8 0h4v14h-4z"/></svg></button><button type="button" class="pause-button reindex-button" :disabled="!modelStatus.scene || !sceneFolders.length" aria-label="Reindex scene photos" title="Reindex scene photos" @click="emit('reset-scenes', false)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><button type="button" class="expand-button" :aria-expanded="sceneOpen" aria-controls="scene-settings" aria-label="Toggle scene settings" @click="sceneOpen = !sceneOpen"><svg :class="['chevron', { rotated: sceneOpen }]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></button></div><div v-show="sceneOpen" id="scene-settings" class="model-content"><ModelInfoCard name="TinyCLIP 8M" parameters="≈ 23.45 million" size="89.7 MiB" :installed="modelStatus.scene" :busy="!!busyModules.scene" :operation="busyModules.scene || ''" :progress="modelProgress.scene || 0" @toggle="changeModel('scene', !modelStatus.scene)" /><SceneClasses :counts="sceneCounts" :running="sceneWorker.running" :scanning="scanning" :error="sceneWorker.error || countsError" @changed="emit('custom-scenes-changed')" /><div class="ai-block"><h4>Search settings</h4><label class="radio-row">Top scenes per photo <input type="number" min="1" max="46" :value="preferences.topK" @change="preferences.topK = Math.max(1, Math.min(46, Math.round(Number($event.target.value) || 3)))"></label><label class="radio-row"><input type="checkbox" :checked="preferences.threshold !== null" @change="preferences.threshold = $event.target.checked ? 0.3 : null"> Minimum similarity</label><input v-if="preferences.threshold !== null" type="number" min="-1" max="1" step="0.01" :value="preferences.threshold" aria-label="Minimum scene similarity" @change="preferences.threshold = Math.max(-1, Math.min(1, Number($event.target.value) || 0))"></div></div></section>
    <section class="model-section"><div :class="['model-header', { 'model-unavailable': !modelStatus.text }]"><span class="model-name">Text Indexing</span><IndexProgress compact :counts="ocrCounts" :enabled="preferences.ocrEnabled" :paused="!preferences.ocrEnabled" :running="ocrWorker.running" :scanning="scanning" :error="ocrWorker.error || textError" :folders="ocrFolders.length" /><button type="button" class="pause-button" :disabled="!modelStatus.text || (ocrComplete && preferences.ocrEnabled)" :aria-label="ocrComplete && preferences.ocrEnabled ? 'Text indexing complete' : preferences.ocrEnabled ? 'Pause text indexing' : 'Resume text indexing'" :title="ocrComplete && preferences.ocrEnabled ? null : preferences.ocrEnabled ? 'Pause text indexing' : 'Resume text indexing'" @click="preferences.ocrEnabled = !preferences.ocrEnabled"><svg v-if="ocrComplete && preferences.ocrEnabled" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12 4 4L19 6"/></svg><svg v-else-if="!preferences.ocrEnabled" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15L19 12z"/></svg><svg v-else viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 5h4v14H6zm8 0h4v14h-4z"/></svg></button><button type="button" class="pause-button" :disabled="!modelStatus.text || !ocrFolders.length" aria-label="Reindex text" title="Reindex text" @click="reindexText"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><button type="button" class="expand-button" :aria-expanded="ocrOpen" aria-controls="text-settings" aria-label="Toggle text settings" @click="ocrOpen = !ocrOpen"><svg :class="['chevron', { rotated: ocrOpen }]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></button></div><div v-show="ocrOpen" id="text-settings" class="model-content"><ModelInfoCard name="PP-OCRv6 Small" parameters="≈ 7.72 million" size="29.6 MiB" :installed="modelStatus.text" :busy="!!busyModules.text" :operation="busyModules.text || ''" :progress="modelProgress.text || 0" @toggle="changeModel('text', !modelStatus.text)" /><p v-if="ocrWorker.error || textError" class="help" role="alert">{{ ocrWorker.error || textError }}</p></div></section>
  </section>
</template>

<style scoped>
.model-header.model-unavailable .model-name,.model-header.model-unavailable .progress-card,.model-header.model-unavailable .pause-button{opacity:.38}.model-header.model-unavailable .pause-button{pointer-events:none}

.missing-model{color:#aab7ad;font-size:11px;white-space:nowrap}

.model-actions{margin:0 0 16px}.model-actions button{padding:8px 12px;border:1px solid #506255;border-radius:6px;background:#29372c;color:#e4ede6;cursor:pointer}.model-actions button:disabled{opacity:.55;cursor:wait}

.ocr-setting{padding:14px 0 18px}.ocr-setting .help{margin:8px 0 0}.ocr-toggle{display:flex;align-items:center;gap:10px;color:#e6ece7;font-weight:700;font-size:14px}.ocr-toggle input{accent-color:#9fc7af}

.confidence-settings label{display:block;margin:12px 0 8px;color:#c7d2c9;font-size:12px}.confidence-controls{display:flex;align-items:center;gap:12px}.confidence-controls input[type=range]{flex:1;min-width:0;accent-color:#9fc7af}.confidence-controls input[type=number]{width:76px;padding:7px;background:#181c19;border:1px solid #465049;border-radius:6px;color:#edf1ed}.confidence-settings button{margin-top:12px;padding:7px 10px;border:1px solid #465049;border-radius:6px;background:#29332b;color:#e4ede6;cursor:pointer;font:inherit;font-size:12px}

.supported-objects summary{display:flex;align-items:center;justify-content:space-between;list-style:none;cursor:pointer;color:#e6ece7;font-size:13px;font-weight:700}.supported-objects summary::-webkit-details-marker{display:none}.supported-objects summary span{font-size:18px;color:#a9c4ae;transition:transform .15s}.supported-objects[open] summary span{transform:rotate(180deg)}.supported-objects[open] .object-labels{margin-top:14px}.supported-objects summary:focus-visible{outline:2px solid #9fc7af;outline-offset:3px}
.object-labels{display:flex;flex-wrap:wrap;gap:7px;max-height:220px;overflow-y:auto;padding:2px 4px 2px 2px}.object-label{padding:6px 9px;border:1px solid #465049;border-radius:5px;background:#272e28;color:#d5dfd7;font-size:12px;line-height:1.2}.object-labels:focus-visible{outline:2px solid #9fc7af;outline-offset:3px}
.model-header .model-name{flex:0 0 120px;font-size:14px;font-weight:700;color:#e6ece7}.pause-button{display:grid;place-items:center;width:36px;height:36px;border:0;border-radius:6px;background:transparent;color:#c8d9cc;cursor:pointer;flex:none}.pause-button:hover:not(:disabled){background:#303b32}.pause-button:disabled{cursor:default;opacity:.6}.pause-button:focus-visible{outline:2px solid #9fc7af;outline-offset:2px}.pause-button svg{width:18px;height:18px}
.model-header .model-switch{display:flex;align-items:center;justify-content:space-between;gap:12px;flex:0 0 115px;color:#e6ece7;font-size:14px;font-weight:700;cursor:pointer}.model-switch input{width:18px;height:18px;accent-color:#9fc7af}.model-switch input:focus-visible{outline:2px solid #9fc7af;outline-offset:3px}
.model-header{gap:8px}.model-header .model-toggle{flex:0 0 115px;gap:6px}.model-header .model-state{margin-left:auto}.model-header .progress-card.compact{flex:1;min-width:0;margin:0}.model-header .expand-button{flex:none}@media(max-width:700px){.model-header{flex-wrap:wrap}.model-header .model-toggle{flex-basis:100px}.model-header .progress-card.compact{min-width:140px}}
.model-header.is-enabled{background:#284b35;color:#d9f1df}.model-header.is-disabled{background:#573037;color:#f4d9db}.model-header .model-toggle{align-self:stretch;margin:-8px 0 -8px -16px;padding:8px 16px;border:0;background:transparent;color:inherit;font:inherit;font-size:14px;font-weight:700;text-align:left}.model-header .model-toggle:hover{background:#ffffff0a}.model-header .model-toggle:focus-visible{outline:2px solid #fff;outline-offset:-3px}.model-state{margin-left:auto;font-size:11px;font-weight:500;opacity:.8}.model-header.is-disabled .expand-button{color:#efc1c5;border-color:#794d53}.model-header.is-enabled .expand-button{color:#b8dfc1;border-color:#45694e}
.model-header{display:flex;align-items:center;justify-content:space-between;min-height:54px;padding:8px 0 8px 16px;border-bottom:1px solid #39433b}.model-header .expand-button{align-self:stretch;width:54px;height:auto;margin:-8px 0;border-left:1px solid #39433b;border-radius:0;display:flex;align-items:center;justify-content:center;padding:0}.model-header .model-toggle{flex:1}.model-toggle{display:flex;align-items:center;gap:10px;color:#e6ece7;font-size:14px;font-weight:700;cursor:pointer}.model-toggle input{width:18px;height:18px;accent-color:#9fc7af}.expand-button{width:36px;height:36px;border:0;border-radius:6px;background:transparent;color:#a9c4ae;cursor:pointer}.expand-button:hover{background:#303b32}.expand-button:focus-visible,.model-toggle input:focus-visible{outline:2px solid #9fc7af;outline-offset:2px}.expand-button .chevron{display:inline-block}.expand-button .chevron.rotated{transform:rotate(180deg)}
.index-folders tr.folder-disabled{opacity:.4}.index-folders tr.folder-disabled input{cursor:not-allowed}
.index-folders{border:1px solid #465049;border-radius:9px;overflow:hidden;margin-bottom:20px}.index-folders table{width:100%;border-collapse:collapse;table-layout:fixed}.index-folders th{background:#292e2a;color:#adbab0;font-size:11px;text-align:center;padding:11px 6px}.index-folders th:first-child{text-align:left;padding-left:14px}.index-folders th:not(:first-child){width:70px}.index-folders td{border-top:1px solid #343b35;padding:10px 6px;text-align:center}.index-folders td:first-child{text-align:left;padding-left:14px;min-width:0}.folder-name{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:12px;color:#e2e9e3}.index-folders small{display:block;color:#b69f96;margin-top:4px;font-size:10px}.index-folders input{width:20px;height:20px;accent-color:#9fc7af;cursor:pointer}.index-folders input:focus-visible{outline:2px solid #9fc7af;outline-offset:3px}.index-folders .empty-folders{padding:12px 14px}

.model-section{margin-top:12px;border:1px solid #39433b;border-radius:9px;background:#202420;overflow:hidden}.model-section summary{list-style:none;display:flex;align-items:center;justify-content:space-between;padding:15px 16px;color:#e6ece7;font-size:14px;font-weight:700;cursor:pointer}.model-section summary::-webkit-details-marker{display:none}.model-section summary:hover{background:#2b342c}.model-section summary:focus-visible{outline:2px solid #9fc7af;outline-offset:-3px}.chevron{font-size:19px;color:#a9c4ae;transition:transform .15s}.model-section[open] .chevron{transform:rotate(180deg)}.model-content{padding:0 16px}.model-content .ai-block:first-child{border-top:1px solid #343a35}.ai-actions{flex-wrap:wrap}
.failure-list{max-height:180px;overflow:auto;margin-top:12px}.failure-list p{font-size:11px!important;overflow-wrap:anywhere}.ai-settings{padding-bottom:25px}.library-link{border:0;padding:0;background:none;color:#9fc7af;font:inherit;text-decoration:underline;cursor:pointer}.ai-heading,.status-heading,.model-row{display:flex;align-items:flex-start;justify-content:space-between;gap:16px}.ai-heading h3{font-size:17px;margin:0;color:#edf1ed}.ai-heading p,.ai-settings .help{font-size:12px;line-height:1.55;color:#9ca79e;margin:6px 0 0}.status-badge{border:1px solid #48534a;color:#a9b9ac;background:#262e28;border-radius:20px;padding:5px 9px;white-space:nowrap;font-size:10px;font-weight:700}.ai-block{padding:20px 0;border-bottom:1px solid #343a35}.ai-block:last-child{border-bottom:0}.ai-block h4{margin:0 0 11px;font-size:13px;color:#e6ece7}.radio-row,.folder-choice{display:flex;align-items:center;gap:8px;margin:10px 0;font-size:13px;color:#d2dad3}.ai-settings input{accent-color:#a9cfb1}.ai-folders{margin:10px 0 0 22px;max-height:140px;overflow:auto;border-left:1px solid #465448;padding-left:12px}.folder-choice span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.empty-folders{font-size:12px!important;margin:8px 0!important}.model-row select,.ai-actions button{border:1px solid #465049;border-radius:6px;background:#272e28;color:#87968a;padding:8px 10px;font:inherit;font-size:12px}.model-row select:disabled,.ai-actions button:disabled{opacity:.65;cursor:not-allowed}.ai-actions button:not(:disabled){color:#e4ede6;cursor:pointer}.ai-actions button:not(:disabled):hover{background:#405447}.status-heading h4{margin:0}.status-caption{font-size:11px;color:#8d9a90}.status-grid{display:grid;grid-template-columns:repeat(3,1fr);gap:8px;margin-top:12px}.status-grid div{display:flex;flex-direction:column;gap:5px;padding:11px;background:#252b26;border:1px solid #363f38;border-radius:7px}.status-grid strong{font-size:18px;color:#e4ede6}.status-grid span{font-size:11px;color:#9ba89d}.ai-actions{display:flex;gap:8px;margin-top:15px}@media(max-width:600px){.ai-heading,.model-row{flex-wrap:wrap}}
.model-header .expand-button .chevron,.supported-objects .settings-chevron{width:18px;height:18px;display:block;transition:transform .18s ease;color:#a9c4ae}.model-header .expand-button .chevron.rotated,.supported-objects[open] .settings-chevron{transform:rotate(90deg)}@media(prefers-reduced-motion:reduce){.model-header .expand-button .chevron,.supported-objects .settings-chevron{transition:none}}
</style>
