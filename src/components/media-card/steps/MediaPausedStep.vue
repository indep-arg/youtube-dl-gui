<template>
  <div class="card-body py-0 pr-0 grow w-full overflow-hidden">
    <h2
        :title="group.title ?? group.url"
        class="card-title block leading-8 overflow-hidden whitespace-nowrap overflow-ellipsis text-base"
    >
      {{ group.title ?? group.url }}
    </h2>

    <base-progress
        v-if="isIndeterminate"
        :id="`${group.id}-progress`"
        variant="warning"
        :value="0"
        :max="100"
    >
      {{ t('media.steps.paused.indeterminate') }}
    </base-progress>
    <base-progress
        v-else
        :id="`${group.id}-progress`"
        :max="100"
        :value="percent"
        variant="warning"
    >
      {{
        capitalizeFirstLetter(t('media.steps.paused.progress', {
          percentage: percent.toFixed(2),
        }))
      }}
    </base-progress>

    <div v-if="!isIndeterminate" class="w-full flex gap-4">
      <p>
        {{ t('media.steps.paused.metadata.eta', { eta: etaDisplay }) }}
      </p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, PropType } from 'vue';
import { useMediaProgressStore } from '../../../stores/media/progress';
import BaseProgress from '../../base/BaseProgress.vue';
import { capitalizeFirstLetter } from '../../../helpers/progress';
import { formatDuration } from '../../../helpers/units';
import { ProgressStage } from '../../../tauri/types/progress';
import { Group } from '../../../tauri/types/group';
import { useI18n } from 'vue-i18n';

const i18n = useI18n();
const t = i18n.t;

const { group } = defineProps({
  group: {
    type: Object as PropType<Group>,
    required: true,
  },
});

const store = useMediaProgressStore();
const progress = computed(() => store.findDownloadProgress(group.id));

const isIndeterminate = computed(() => progress.value?.stage !== ProgressStage.downloading);

const percent = computed(() =>
  progress.value?.percentage ?? 0);

const etaDisplay = computed(() =>
  progress.value?.etaSecs != null ? formatDuration(progress.value.etaSecs) : '-');
</script>
