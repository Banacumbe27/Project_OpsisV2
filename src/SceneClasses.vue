<script setup>
import { ref, computed, watch, onMounted, onBeforeUnmount } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { confirm } from '@tauri-apps/plugin-dialog'
const props = defineProps({ counts: { type: Object, default: null }, running: Boolean, scanning: Boolean, error: { type: String, default: '' } })
const emit = defineEmits(['changed'])
const waitingForUpdate = ref(false), observedWork = ref(false)
watch(() => [props.running, props.counts?.pending, props.counts?.failed, props.counts?.indexed], ([running, pending, failed, indexed]) => { if (!waitingForUpdate.value) return; if (running || pending > 0) observedWork.value = true; if (observedWork.value && !running && pending === 0 && !failed && indexed > 0) waitingForUpdate.value = false })
const state = computed(() => { if (props.running) return 'indexing'; if (waitingForUpdate.value || props.scanning || props.error || !props.counts || !props.counts.indexed || props.counts.pending || props.counts.failed) return 'pending'; return 'ready' })
const scenes = ref([]), editing = ref(null), name = ref(''), prompt = ref(''), error = ref(''), busy = ref(false)
async function load() { try { scenes.value = await invoke('scene_definitions') } catch (e) { error.value = String(e) } }
onMounted(load)
function open(scene = null) { editing.value = scene || { isNew: true }; name.value = scene?.label || ''; prompt.value = scene?.description || ''; error.value = '' }
function onKey(e) { if (e.key === 'Escape' && editing.value) { e.preventDefault(); e.stopImmediatePropagation(); editing.value = null } }
onMounted(() => window.addEventListener('keydown', onKey, true))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey, true))
async function removeScene() {
  if (!editing.value || editing.value.isNew || editing.value.builtin || busy.value) return
  const label = editing.value.label
  try {
    const accepted = await confirm(`Delete “${label}”? Scene photos will be reindexed.`, { title: 'Delete scene', kind: 'warning', okLabel: 'Delete', cancelLabel: 'Cancel' })
    if (!accepted) return
    busy.value = true; error.value = ''
    const items = await invoke('custom_scenes')
    if (!items.some(item => item.label === label)) throw new Error('Scene no longer exists. Reopen the editor.')
    await invoke('save_custom_scenes', { classes: items.filter(item => item.label !== label) })
    waitingForUpdate.value = true; observedWork.value = false; editing.value = null; await load(); emit('changed')
  } catch (e) { error.value = String(e) } finally { busy.value = false }
}
async function save() {
  busy.value = true; error.value = ''
  try {
    const label = name.value.trim(), description = prompt.value.trim()
    if (!label || !description) throw new Error('Enter a scene name and prompt.')
    if (editing.value.builtin) await invoke('save_builtin_scene', { builtin: editing.value.builtin, label, description })
    else {
      const items = await invoke('custom_scenes')
      const index = editing.value.isNew ? -1 : items.findIndex(item => item.label === editing.value.label)
      if (!editing.value.isNew && index < 0) throw new Error('Scene no longer exists. Reopen the editor.')
      if (index < 0) items.push({ label, description }); else items[index] = { label, description }
      await invoke('save_custom_scenes', { classes: items })
    }
    waitingForUpdate.value = true; observedWork.value = false; editing.value = null; await load(); emit('changed')
  } catch (e) { error.value = String(e) } finally { busy.value = false }
}
</script>
<template>
  <details class="scenes"><summary>Supported scenes <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></summary><div class="scene-tags"><button type="button" class="add" @click="open()">+ Add</button><button v-for="(scene, i) in scenes" :key="scene.builtin || `custom-${i}`" type="button" :class="`scene-${state}`" @click="open(scene)">{{ scene.label }}</button></div><p v-if="state === 'pending'" class="scene-status pending">Reindex to apply changes</p><p v-else-if="state === 'indexing'" class="scene-status indexing">Indexing…</p><p v-if="error && !editing" role="alert">{{ error }}</p></details>
  <Teleport to="body"><div v-if="editing" class="scene-overlay" @click.self="editing = null"><form class="scene-dialog" role="dialog" aria-modal="true" aria-labelledby="scene-dialog-title" @submit.prevent="save"><h3 id="scene-dialog-title">{{ editing.isNew ? 'Add scene' : 'Edit scene' }}</h3><label>Scene name<input v-model="name" maxlength="80" required autofocus></label><label>Scene prompt<textarea v-model="prompt" maxlength="300" rows="3" required></textarea></label><p v-if="error" class="scene-error" role="alert">{{ error }}</p><div class="scene-dialog-actions"><button v-if="!editing.isNew && !editing.builtin" type="button" class="scene-delete" :disabled="busy" @click="removeScene">Delete</button><button type="button" :disabled="busy" @click="editing = null">Cancel</button><button type="submit" :disabled="busy">{{ busy ? 'Saving…' : 'Save' }}</button></div></form></div></Teleport>
</template>
<style scoped>
.scenes{padding:20px 0;border-bottom:1px solid #343a35}.scenes summary{display:flex;align-items:center;justify-content:space-between;list-style:none;cursor:pointer;color:#e6ece7;font-size:13px;font-weight:700}.scenes summary::-webkit-details-marker{display:none}.scenes summary svg{width:17px;height:17px;color:#a9c4ae;transition:transform .15s}.scenes[open] summary svg{transform:rotate(90deg)}.scene-tags{display:flex;flex-wrap:wrap;gap:7px;max-height:220px;overflow-y:auto;margin-top:14px}.scene-tags button{padding:6px 9px;border:1px solid #465049;border-radius:5px;background:#272e28;color:#d5dfd7;font-size:12px;cursor:pointer}.scene-tags button.scene-pending{background:#4d292d;border-color:#a65a61;color:#ffd7da}.scene-tags button.scene-indexing{background:#514722;border-color:#b59d4c;color:#fff0b8}.scene-tags button.scene-ready{background:#293d2e;border-color:#55785c;color:#d9efdd}.scene-status{margin:9px 0 0;font-size:11px}.scene-status.pending{color:#f29ca4}.scene-status.indexing{color:#e8ce6e}.scene-tags button:hover{background:#3a5040}.scene-tags .add{border-color:#789981;color:#c9e9d0}.scene-overlay{position:fixed;inset:0;z-index:1500;display:grid;place-items:center;background:#000a}.scene-dialog{width:min(420px,calc(100vw - 32px));padding:24px;border:1px solid #506255;border-radius:12px;background:#252d27;color:#eaf0eb;box-shadow:0 16px 50px #0009}.scene-dialog h3{margin:0 0 18px}.scene-dialog label{display:grid;gap:7px;margin:14px 0;color:#c7d2c9;font-size:13px}.scene-dialog input,.scene-dialog textarea{width:100%;padding:10px;background:#181c19;color:#edf1ed;border:1px solid #465049;border-radius:6px;font:inherit}.scene-dialog-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:20px}.scene-dialog-actions button{padding:8px 14px;background:#29372c;border:1px solid #506255;border-radius:6px;color:#edf1ed;cursor:pointer}.scene-dialog-actions .scene-delete{margin-right:auto;color:#f4b1b7;border-color:#8f555c;background:#512e32}.scene-dialog-actions .scene-delete:hover{background:#693b40}.scene-error{color:#f3a9a9;font-size:12px}
</style>
