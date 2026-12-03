<script setup>
defineProps({ name: { type: String, required: true }, parameters: { type: String, required: true }, size: { type: String, required: true }, installed: Boolean, busy: Boolean, operation: { type: String, default: '' }, progress: { type: Number, default: 0 } })
const emit = defineEmits(['toggle'])
</script>
<template>
  <section :class="['model-info', { missing: !installed }]" aria-label="Model information">
    <div class="model-info-head"><div><span class="model-info-label">Model</span><h4>{{ name }}</h4></div><button type="button" :class="['model-button', { uninstall: installed }]" :disabled="busy" @click="emit('toggle')">{{ busy ? (operation === 'install' ? `Installing… ${progress}%` : 'Uninstalling…') : installed ? 'Uninstall' : 'Install' }}</button></div>
    <dl><div><dt>Parameters</dt><dd>{{ parameters }}</dd></div><div><dt>Size</dt><dd>{{ size }}</dd></div></dl>
  </section>
</template>
<style scoped>
.model-info.missing{background:#3a2428;border-color:#70444a}.model-button{padding:7px 12px;border:1px solid #718f79;border-radius:6px;background:#354d3a;color:#edf4ee;cursor:pointer}.model-button.uninstall{background:#66343a;border-color:#a7626b;color:#ffe4e6}.model-button:disabled{opacity:.6;cursor:wait}

.model-info{margin:16px 0;padding:16px;border:1px solid #3d4b40;border-radius:8px;background:#252d27}.model-info-head{display:flex;align-items:flex-start;justify-content:space-between;gap:12px}.model-info-label{color:#9eafa2;text-transform:uppercase;letter-spacing:.09em;font-size:10px;font-weight:700}.model-info h4{margin:6px 0 4px;color:#e9f0ea;font-size:14px}.model-info p{margin:0;color:#a7b5aa;font-size:12px;line-height:1.45}.model-format{padding:4px 7px;border:1px solid #506255;border-radius:5px;color:#b8d0bc;font-size:10px;font-weight:700}.model-info dl{display:grid;grid-template-columns:1fr 1fr;gap:12px;margin:16px 0 0;padding-top:12px;border-top:1px solid #3a463c}.model-info dt{font-size:11px;color:#9eafa2}.model-info dd{margin:5px 0 0;color:#e4ebe5;font-size:13px;font-weight:600}.model-info .model-detail{margin-top:12px;font-size:11px}
</style>
