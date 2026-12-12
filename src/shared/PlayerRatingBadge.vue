<script setup lang="ts">
import MaggotRating from "./MaggotRating.vue";
import StrengthRating from "./StrengthRating.vue";
import type { PlayerRating } from "./usePlayerRatings";

defineProps<{ rating?: PlayerRating; compact?: boolean; detailed?: boolean; gradeOnly?: boolean }>();
</script>

<template>
  <MaggotRating v-if="rating?.maggot" :rating="rating.maggot" :numeric="compact" />
  <StrengthRating v-if="rating?.strength" :rating="rating.strength" :compact="compact" :detailed="detailed" :grade-only="gradeOnly" />
</template>
