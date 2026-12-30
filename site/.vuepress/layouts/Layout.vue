<script setup lang="ts">
import { ref, watch } from 'vue'
import { usePageData } from 'vuepress/client'
import SiteHeader from '../components/SiteHeader.vue'
import DocsLayout from './DocsLayout.vue'

const page = usePageData()
const menuOpen = ref(false)

function closeMenus(): void {
  menuOpen.value = false
}

watch(
  () => page.value.path,
  () => closeMenus(),
)
</script>

<template>
  <div class="rg-site">
    <SiteHeader
      :standalone="false"
      :menu-open="menuOpen"
      @toggle-menu="menuOpen = !menuOpen"
      @close-menu="closeMenus"
    />
    <DocsLayout :sidebar-open="menuOpen" @close-sidebar="closeMenus" />
  </div>
</template>
