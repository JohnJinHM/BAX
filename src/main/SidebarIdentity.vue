<template>
  <div class="sidebar-identity">
    <div class="identity-line">
      <slot name="name" />
      <div class="badge-line"><slot /></div>
    </div>
    <slot name="value" />
  </div>
</template>

<style scoped>
.sidebar-identity { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 4px; min-width: 0; white-space: nowrap; }
.identity-line { display: flex; align-items: center; gap: 3px; min-width: 0; }
.identity-line > :slotted(:first-child) { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.badge-line { display: flex; flex: none; align-items: center; gap: 2px; max-width: calc(100% - 2.5em); overflow-x: auto; scrollbar-width: thin; }
.badge-line:not(:has(> *)) { display: none; }
.badge-line :deep(.strength-rating) { margin-inline-start: 0; }
</style>
