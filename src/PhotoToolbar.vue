<script setup>
import { ref, computed, onMounted, onBeforeUnmount, nextTick } from 'vue'

const props = defineProps({ settings: { type: Object, required: true } })
const emit = defineEmits(['change'])
const open = ref(false)
const expanded = ref(false)
const root = ref(null)
const trigger = ref(null)
const labels = { grid: 'Grid', list: 'List' }
const viewLabel = computed(() => labels[props.settings.mode] || 'Grid')
function update(key, value) { emit('change', { ...props.settings, [key]: value }) }
function choose(mode) { update('mode', mode); open.value = false; nextTick(() => trigger.value?.focus()) }
function chooseColumns(n) { emit('change', { ...props.settings, mode: 'grid', columns: n }); open.value = false; nextTick(() => trigger.value?.focus()) }
function toggleMenu() { open.value = !open.value; if (open.value) expanded.value = props.settings.mode === 'grid' }
function outside(event) { if (open.value && !root.value?.contains(event.target)) open.value = false }
function keydown(event) { if (event.key === 'Escape' && open.value) { event.preventDefault(); open.value = false; nextTick(() => trigger.value?.focus()) } }
onMounted(() => { document.addEventListener('pointerdown', outside); document.addEventListener('keydown', keydown) })
onBeforeUnmount(() => { document.removeEventListener('pointerdown', outside); document.removeEventListener('keydown', keydown) })
</script>
<template>
  <div class="photo-toolbar" aria-label="Photo display options">
    <div class="sort-controls">
      <label class="sort-label"><span>Sort by</span><select :value="settings.sort" @change="update('sort', $event.target.value)"><option value="modified">Date modified</option><option value="name">Name</option><option value="size">Size</option><option value="type">File type</option></select></label>
      <button class="direction" type="button" :title="settings.direction === 'asc' ? 'Ascending' : 'Descending'" :aria-label="settings.direction === 'asc' ? 'Ascending; switch to descending' : 'Descending; switch to ascending'" @click="update('direction', settings.direction === 'asc' ? 'desc' : 'asc')">{{ settings.direction === 'asc' ? '↑' : '↓' }}</button>
    </div>
    <div ref="root" class="view-picker">
      <button ref="trigger" class="view-trigger" type="button" aria-haspopup="true" :aria-expanded="open" @click="toggleMenu"><span class="view-label">View</span><span class="current-view">{{ viewLabel }}</span><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 6 4 4 4-4"/></svg></button>
      <div v-if="open" class="view-menu" aria-label="Choose view">
        <div class="grid-choice"><button class="menu-option grid-main" type="button" @click="choose('grid')"><span class="option-name">Grid</span><span v-if="settings.mode === 'grid'" class="check">✓</span></button><button class="expand-grid" type="button" :aria-expanded="expanded" aria-label="Grid column options" @click="expanded = !expanded"><svg :class="{ rotated: expanded }" viewBox="0 0 16 16" aria-hidden="true"><path d="m6 4 4 4-4 4"/></svg></button></div>
        <div v-if="expanded" class="grid-options"><div class="size-grid"><button v-for="n in [3, 5, 10]" :key="n" type="button" :class="['size-option', { selected: settings.mode === 'grid' && settings.columns === n }]" :aria-label="`${n} columns`" :aria-pressed="settings.mode === 'grid' && settings.columns === n" @click="chooseColumns(n)">{{ n }}×{{ n }}</button></div></div>
        <button v-for="option in [{id:'list', label:'List'}]" :key="option.id" class="menu-option" type="button" @click="choose(option.id)"><span class="option-name">{{ option.label }}</span><span v-if="settings.mode === option.id" class="check">✓</span></button>
      </div>
    </div>
  </div>
</template>
<style scoped>
.size-grid{grid-template-columns:repeat(3,1fr) !important}
.photo-toolbar{display:flex;align-items:center;gap:16px;flex-wrap:wrap;color:#c1c9c2;font-size:12px}.sort-controls{display:flex;align-items:center;gap:7px}.sort-label{display:flex;align-items:center;gap:10px;white-space:nowrap}.sort-label>span,.view-label{color:#9da8a0}.photo-toolbar select,.direction,.view-trigger{height:36px;border:1px solid #465149;background:#202521;color:#e3eae4;border-radius:7px;padding:0 11px;font:inherit}.photo-toolbar select{cursor:pointer;min-width:142px}.direction{width:36px;padding:0;font-size:18px;cursor:pointer}.direction:hover,.view-trigger:hover{border-color:#86a691;background:#29332b}.view-picker{position:relative}.view-trigger{display:flex;align-items:center;gap:12px;cursor:pointer;min-width:145px}.current-view{color:#e6ece7;flex:1;text-align:left}.view-trigger svg,.expand-grid svg{width:16px;height:16px;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}.view-menu{position:absolute;right:0;top:calc(100% + 8px);width:242px;z-index:20;padding:8px;background:#202521;border:1px solid #465149;border-radius:10px;box-shadow:0 18px 45px #0009}.menu-heading,.options-title{font-size:9px;font-weight:700;letter-spacing:.12em;color:#86958a;padding:8px 10px}.menu-option,.expand-grid{border:0;background:transparent;color:#e1e8e2;cursor:pointer;font:inherit}.menu-option{display:flex;align-items:center;justify-content:space-between;width:100%;min-height:36px;border-radius:6px;text-align:left;padding:8px 10px}.menu-option:hover,.expand-grid:hover{background:#303b32}.grid-choice{display:flex}.grid-main{flex:1}.expand-grid{display:grid;place-items:center;width:36px;border-radius:6px;color:#aab9ad}.expand-grid svg{transition:transform .15s}.expand-grid svg.rotated{transform:rotate(90deg)}.check{color:#b2d6ba}.grid-options{margin:2px 3px 6px;padding:0 4px 7px;border-left:1px solid #465c4a}.size-grid{display:grid;grid-template-columns:repeat(4,1fr);gap:5px;padding:0 6px}.size-option{height:30px;border:1px solid #465149;border-radius:5px;background:#272e28;color:#cbd6cc;cursor:pointer;font:inherit}.size-option:hover,.size-option.selected{background:#405747;border-color:#85aa90;color:#edfff0}.grid-options p{margin:8px 7px 0;font-size:10px;color:#87968b}.photo-toolbar button:focus-visible,.photo-toolbar select:focus-visible{outline:2px solid #b5d2bf;outline-offset:2px}
</style>
