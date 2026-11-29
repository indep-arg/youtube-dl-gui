<template>
  <article>
    <base-sub-nav>
      <button v-if="isPaused" @click="downloadItem" class="btn btn-warning">{{ t('common.resume') }}</button>
      <button v-else @click="downloadItem" class="btn btn-primary">{{ t('common.download') }}</button>
      <template v-slot:title>
        <div role="tablist" class="tabs tabs-box flex gap-2">
          <router-link exactActiveClass="tab-active" role="tab" :to="{ name: 'preferences.quality', params: { groupId } }" class="tab">{{ t('media.preferences.tabs.quality') }}</router-link>
          <router-link exactActiveClass="tab-active" role="tab" :to="{ name: 'preferences.output', params: { groupId } }" class="tab">{{ t('settings.output.legend') }}</router-link>
          <router-link exactActiveClass="tab-active" role="tab" :to="{ name: 'preferences.subtitles', params: { groupId } }" class="tab">{{ t('subtitles.title') }}</router-link>
          <router-link exactActiveClass="tab-active" role="tab" :to="{ name: 'preferences.network', params: { groupId } }" class="tab">{{ t('media.preferences.tabs.network') }}</router-link>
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
