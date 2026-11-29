<template>
  <article>
    <base-sub-nav>
      <button v-if="isPaused" @click="downloadItem" class="btn btn-warning">{{ t('common.resume') }}</button>
      <button v-else @click="downloadItem" class="btn btn-primary">{{ t('common.download') }}</button>
      <template v-slot:title>
        <div role="tablist" class="tabs tabs-box flex gap-2">
          <router-link exactActiveClass="tab-active" role="tab" :to="{ name: 'group.metadata', params: { groupId } }" class="tab">{{ t('media.view.tabs.metadata') }}</router-link>
          <router-link exactActiveClass="tab-active" role="tab" :to="{ name: 'group.logs', params: { groupId } }" class="tab">{{ t('media.view.tabs.logs') }}</router-link>
        </div>
      </template>
    </base-sub-nav>
    <router-view/>
  </article>
</template>

<script setup lang="ts">

import BaseSubNav from '../../components/base/BaseSubNav.vue';
import { useI18n } from 'vue-i18n';
import { useGroupDownload } from '../../composables/useGroupDownload.ts';

const { groupId } = defineProps({
  groupId: {
    type: String,
    required: true,
  },
});

const { t } = useI18n();
const { isPaused, downloadItem } = useGroupDownload(() => groupId);
</script>
