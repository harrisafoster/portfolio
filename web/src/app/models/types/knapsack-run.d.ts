import { AvailableKnapsacks } from './available-knapsacks';
import { KnapSackResult } from './knapsack-result';
import { KnapsackRunStatus } from './knapsack-run-status';

export type KnapsackRun = {
  type: AvailableKnapsacks;
  label: string;
  description: string;
  status: KnapsackRunStatus;
  result?: KnapSackResult;
  error?: string;
};
