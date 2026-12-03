<script setup>
import { ref, computed, watch, onBeforeUnmount, nextTick } from 'vue'
import { searchScore } from './fuzzySearch'
const props = defineProps({ modelValue: { type: String, default: '' }, selectedTags: { type: Array, default: () => [] }, objects: { type: Object, required: true }, scenes: { type: Object, required: true }, photos: { type: Array, required: true }, topK: { type: Number, default: 3 }, threshold: { type: Number, default: null } })
const emit = defineEmits(['update:modelValue', 'submit', 'remove-tag'])
const focused = ref(false)
const dismissed = ref(false)
const active = ref(-1)
const tagScroller = ref(null)
watch(() => props.selectedTags.length, async () => { await nextTick(); if (tagScroller.value) tagScroller.value.scrollLeft = tagScroller.value.scrollWidth })
const parents = { forest: 'nature', mountains: 'nature', sea: 'nature', beach: 'nature', desert: 'nature', city: 'urban', buildings: 'urban' }
const tagList = computed(() => {
  const tags = new Map()
  function add(label, type) { const key = `${type}:${label.toLocaleLowerCase()}`; if (!tags.has(key)) tags.set(key, { label, type }) }
  for (const photo of props.photos) {
    for (const tag of props.objects[photo.path] || []) add(tag, 'object')
    for (const [tag, score] of (props.scenes[photo.path] || []).slice(0, props.topK)) {
      if (props.threshold != null && score < props.threshold) continue
      add(tag, 'scene'); if (parents[tag]) add(parents[tag], 'scene')
    }
  }
  return [...tags.values()]
})
const debounced = ref('')
let timer
watch(() => props.modelValue, value => { clearTimeout(timer); if (!value.trim()) { debounced.value = ''; return } timer = setTimeout(() => { debounced.value = value.trim() }, 200) }, { immediate: true })
onBeforeUnmount(() => clearTimeout(timer))
const suggestions = computed(() => {
  const text = props.modelValue.trim()
  if (!text) return []
  const matches = debounced.value === text ? tagList.value.map(item => ({ ...item, score: searchScore(text, [item.label]) })).filter(item => Number.isFinite(item.score)).sort((a, b) => a.score - b.score || a.label.localeCompare(b.label) || a.type.localeCompare(b.type)).slice(0, 8) : []
  return [{ label: text, type: 'text' }, ...matches]
})
const open = computed(() => focused.value && !dismissed.value && suggestions.value.length > 0)
watch(() => props.modelValue, () => { active.value = -1 })
function input(event) { dismissed.value = false; emit('update:modelValue', event.target.value) }
function select(item) { if (item.type === 'text') emit('update:modelValue', item.label); emit('submit', item); dismissed.value = true; active.value = -1 }
function keydown(event) {
  if (event.key === 'Backspace' && !props.modelValue && props.selectedTags.length) { event.preventDefault(); emit('remove-tag', props.selectedTags.length - 1); return }
  if (event.key === 'Escape') { dismissed.value = true; active.value = -1; return }
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { if (!suggestions.value.length) return; event.preventDefault(); dismissed.value = false; const delta = event.key === 'ArrowDown' ? 1 : -1; active.value = active.value < 0 ? (delta === 1 ? 0 : suggestions.value.length - 1) : (active.value + delta + suggestions.value.length) % suggestions.value.length }
  else if (event.key === 'Enter') { event.preventDefault(); if (props.modelValue.trim()) select(open.value && active.value >= 0 ? suggestions.value[active.value] : { label: props.modelValue.trim(), type: 'text' }) }
}
</script>
<template>
  <div class="search-container" @focusout="focused = $event.currentTarget.contains($event.relatedTarget)">
    <div class="search-box"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.8"/><path d="m16 16 4.2 4.2" stroke-linecap="round"/></svg><div ref="tagScroller" class="search-scroll"><span v-for="(tag, i) in selectedTags" :key="`${tag.type}-${tag.label}`" class="search-chip">{{ tag.label }}<button type="button" :aria-label="`Remove ${tag.label} ${tag.type} tag`" @click="emit('remove-tag', i)">×</button></span><input :value="modelValue" type="search" placeholder="Search" aria-label="Search photos by filename or tag" role="combobox" aria-autocomplete="list" :aria-expanded="open" aria-controls="search-suggestions" :aria-activedescendant="open && active >= 0 ? `suggestion-${active}` : undefined" @focus="focused = true; dismissed = false" @input="input" @keydown="keydown"></div></div>
    <ul v-if="open" id="search-suggestions" class="suggestions" role="listbox"><li v-for="(item, index) in suggestions" :id="`suggestion-${index}`" :key="`${item.type}-${item.label}`" role="option" :aria-selected="active === index" :class="{ active: active === index }" @mousedown.prevent @click="select(item)" @mousemove="active = index">
      <svg v-if="item.type === 'text'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.8"/><path d="m16 16 4.2 4.2"/></svg>
      <svg v-else-if="item.type === 'object'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><path d="M12 2.5 21 7.5v9L12 21.5l-9-5v-9z M3 7.5l9 5 9-5M12 12.5v9"/></svg>
      <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="3" width="19" height="18" rx="3"/><circle cx="16.5" cy="7.5" r="2"/><path d="m3 17 5.4-6.3a1 1 0 0 1 1.5 0l3.1 3.5 1.6-1.7a1 1 0 0 1 1.5 0l4.9 5.5M3 18.5c4-1.5 7-1.2 10 .2s5 1.2 8-.1"/></svg>
      <span v-if="item.type === 'text'">Search for “{{ item.label }}”</span><span v-else>{{ item.label }}</span><small v-if="item.type !== 'text'">{{ item.type === 'scene' ? 'Scene' : 'Object' }}</small></li></ul>
  </div>
</template>
<style scoped>
.search-container{position:relative;margin-left:auto;width:300px;max-width:100%}.search-container .search-box{margin:0;width:100%;height:43px;min-width:0}.search-scroll{display:flex;align-items:center;gap:8px;min-width:0;flex:1;overflow-x:auto;overflow-y:hidden;scrollbar-width:none}.search-scroll::-webkit-scrollbar{display:none}.search-container .search-box input{min-width:80px;flex:1}.search-chip{flex:none;white-space:nowrap}.search-chip{display:inline-flex;align-items:center;gap:5px;padding:3px 6px;border:1px solid #829f89;border-radius:5px;background:#34463a;color:#e2eee5;font-size:12px}.search-chip button{border:0;padding:0;background:none;color:inherit;cursor:pointer;font-size:16px;line-height:1}.suggestions{position:absolute;top:calc(100% + 8px);right:0;width:100%;z-index:25;margin:0;padding:5px;list-style:none;background:#202521;border:1px solid #465149;border-radius:10px;box-shadow:0 15px 40px #0009}.suggestions li{display:flex;align-items:center;gap:11px;padding:10px;border-radius:6px;color:#dce8df;cursor:pointer;font-size:13px}.suggestions li.active,.suggestions li:hover{background:#34463a}.suggestions svg{width:20px;height:20px;flex:none;color:inherit}.suggestions span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}.suggestions small{font-size:10px;color:#a6b6aa}
</style>
