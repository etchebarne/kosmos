import { z } from "zod";
import { defineMethod } from "./method.ts";

export const OnboardingStateSchema = z.object({ completed: z.boolean() });
export type OnboardingState = z.infer<typeof OnboardingStateSchema>;

export const onboardingState = defineMethod({
  name: "onboarding.state",
  params: z.object({}),
  result: OnboardingStateSchema,
});

export const onboardingComplete = defineMethod({
  name: "onboarding.complete",
  params: z.object({}),
  result: OnboardingStateSchema,
});
