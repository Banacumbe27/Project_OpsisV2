<script setup>
import { ref, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
const emit = defineEmits(['changed'])
const scenes = ref([])
const label = ref('')
const description = ref('')
const editing = ref(null)
const error = ref('')
const busy = ref(false)
async function load() { try { scenes.value = await invoke('custom_scenes') } catch (e) { error.value = String(e) } }
onMounted(load)
async function persist(items) {
  busy.value = true; error.value = ''
  try { await invoke('save_custom_scenes', { classes: items }); scenes.value = items; emit('changed'); return true }
  catch (e) { error.value = String(e); return false }
  finally { busy.value = false }
}
async function save() {
  const item = { label: label.value.trim(), description: description.value.trim() }
  if (!item.label || !item.description) { error.value = 'Enter a label and description.'; return }
  const items = scenes.value.map(scene => ({ ...scene }))
  if (editing.value === null) items.push(item); else items[editing.value] = item
  if (await persist(items)) { label.value = ''; description.value = ''; editing.value = null }
}
function edit(i) { editing.value = i; label.value = scenes.value[i].label; description.value = scenes.value[i].description; error.value = '' }
async function remove(i) { if (await persist(scenes.value.filter((_, index) => index !== i))) { editing.value = null; label.value = ''; description.value = '' } }
</script>
<template>
  <div class="ai-block custom-scenes">
    <h4>Custom scenes</h4>
    <p class="help">Add a label and a description.</p>
    <ul v-if="scenes.length" class="scene-list"><li v-for="(scene, i) in scenes" :key="scene.label"><div><strong>{{ scene.label }}</strong><span>{{ scene.description }}</span></div><button type="button" :disabled="busy" @click="edit(i)">Edit</button><button type="button" :disabled="busy" :aria-label="`Remove ${scene.label}`" @click="remove(i)">Remove</button></li></ul>
    <form class="scene-form" @submit.prevent="save"><label>Label<input v-model="label" maxlength="80" placeholder="waterfall" required></label><label>Description<input v-model="description" maxlength="300" placeholder="a photo of a waterfall" required></label><div class="scene-actions"><button type="submit" :disabled="busy">{{ editing === null ? 'Add scene' : 'Save changes' }}</button><button v-if="editing !== null" type="button" @click="editing = null; label = ''; description = ''; error = ''">Cancel</button></div></form>
    <p v-if="error" class="scene-error" role="alert">{{ error }}</p>
  </div>
</template>
<style scoped>
.custom-scenes{padding:20px 0;border-bottom:1px solid #343a35}.custom-scenes h4{margin:0;font-size:13px;color:#e6ece7}.custom-scenes .help{font-size:12px;line-height:1.5;color:#9ca79e;margin:6px 0 12px}.scene-list{list-style:none;padding:0;margin:12px 0}.scene-list li{display:flex;align-items:center;gap:6px;border-bottom:1px solid #39433b;padding:9px 0}.scene-list li div{flex:1;min-width:0}.scene-list strong,.scene-list span{display:block;overflow-wrap:anywhere;font-size:12px}.scene-list span{color:#9ca79e;margin-top:4px}.scene-form{display:grid;gap:10px}.scene-form label{display:grid;gap:5px;color:#c7d2c9;font-size:12px}.scene-form input{width:100%;padding:9px;background:#181c19;color:#edf1ed;border:1px solid #465049;border-radius:6px;font:inherit}.scene-actions{display:flex;gap:8px}.custom-scenes button{border:1px solid #465049;border-radius:6px;background:#29332b;color:#e4ede6;padding:7px 10px;font:inherit;font-size:12px;cursor:pointer}.custom-scenes button:disabled{opacity:.5;cursor:wait}.scene-error{color:#f3a9a9!important;font-size:12px!important}
</style>
