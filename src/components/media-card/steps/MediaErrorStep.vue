<template>
  <div class="card-body py-0 pr-0 grow w-full min-w-0 overflow-hidden">
    <h2
      :title="group.title ?? group.url"
      class="card-title w-full block shrink-0 leading-8 overflow-hidden whitespace-nowrap text-ellipsis text-base"
    >
      {{ group.title ?? group.url }}
    </h2>
    <base-progress
      :id="`${group.id}-progress`"
      :max="100"
      :value="100"
      variant="error"
      class="shrink-0"
    >
      {{ t('media.steps.error.errorPrefix', { message: diagnosticDisplay.shortMessage }) }}
    </base-progress>
    <!-- A fixed number of lines, so the text is never cut in the middle of a line; the full text is in the tooltip. -->
    <p class="min-h-0 break-words leading-5 line-clamp-2" :title="diagnosticDisplay.message">{{ diagnosticDisplay.message }}</p>
    <div class="w-full flex shrink-0 gap-4">
      <router-link :to="{ name: 'group.logs', params: { groupId: group.id } }" class="btn btn-sm btn-subtle">{{ t('media.steps.error.showFull') }}</router-link>
      <router-link v-if="errorAction" :to="errorAction.to" class="btn btn-sm btn-subtle">{{ errorAction.label }}</router-link>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, PropType } from 'vue';
import BaseProgress from '../../base/BaseProgress.vue';
import { Group } from '../../../tauri/types/group';
import { useI18n } from 'vue-i18n';
import { useMediaDiagnosticsStore } from '../../../stores/media/diagnostics.ts';
import { useDiagnostic } from '../../../composables/useDiagnostic.ts';
import { useSettingsStore } from '../../../stores/settings';

const i18n = useI18n();
const t = i18n.t;

const { group } = defineProps({
  group: {
    type: Object as PropType<Group>,
    required: true,
  },
});

const diagnosticsStore = useMediaDiagnosticsStore();
const settingsStore = useSettingsStore();

const SITE_CHANGED_CODES = ['unableToExtractInitialData', 'unableToExtractIdOrInfo', 'nsigExtractionFailed'];

const lastFatal = computed(() => diagnosticsStore.findLastFatalByGroupId(group.id));
const lastDiagnostic = computed(() => diagnosticsStore.findLastDiagnosticByGroupId(group.id));

function diagnosticFromFatal(fatal: MediaFatal, code: string, raw: string): MediaDiagnostic {
  return {
    id: fatal.id,
    code,
    groupId: group.id,
    raw,
    message: fatal.message,
    level: 'error',
    component: 'runner',
    timestamp: fatal.timestamp,
  };
}

const error = computed((): MediaDiagnostic => {
  const fatal = lastFatal.value;
  if (fatal?.internal) {
    return diagnosticFromFatal(fatal, 'unknown', fatal.details ?? 'unknown');
  }
  if (fatal && lastDiagnostic.value) {
    return lastDiagnostic.value;
  }
  if (fatal?.exitCode === 101) {
    return diagnosticFromFatal(fatal, 'rejectedByFilter', fatal.details ?? '');
  }
  return {
    id: 'unknown',
    code: 'unknown',
    groupId: group.id,
    raw: 'unknown',
    message: 'unknown',
    level: 'error',
    component: null,
    timestamp: 0,
  };
});

const { diagnosticDisplay } = useDiagnostic(error, true);
const errorAction = computed(() => {
  if (error.value.code.includes('signIn')) {
    return {
      label: t('media.steps.error.signIn'),
      to: { name: 'authentication' as const },
    };
  }

  if (error.value.code === 'rejectedByFilter') {
    return {
      label: t('media.steps.error.filters'),
      to: { name: 'input-filters' as const },
    };
  }

  // A site that changed: the fix usually comes out first in the nightly builds.
  const siteChanged = SITE_CHANGED_CODES.includes(error.value.code)
    || (error.value.code === 'unknown' && error.value.component !== 'runner');
  if (siteChanged && settingsStore.settings.update.ytDlpChannel === 'stable') {
    return {
      label: t('media.steps.error.tryNightly'),
      to: { name: 'settings.system' as const },
    };
  }

  return null;
});

</script>
