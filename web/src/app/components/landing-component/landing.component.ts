import { Component, DestroyRef, inject, OnInit, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { AvailableKnapsacks } from '@models/types/available-knapsacks';
import { KnapsackRun } from '@models/types/knapsack-run';
import { SystemTelemetry } from '@models/types/system-telemetry';
import { KnapsackService } from '@services/knapsack.service';
import { TelemetryService } from '@services/telemetry.service';
import { take } from 'rxjs';

@Component({
  imports: [],
  selector: 'portfolio-landing-component',
  styleUrl: './landing.component.scss',
  templateUrl: './landing.component.html',
})
export class LandingComponent implements OnInit {
  private readonly telemetryService: TelemetryService = inject(TelemetryService);
  private readonly knapsackService: KnapsackService = inject(KnapsackService);
  private readonly destroyRef: DestroyRef = inject(DestroyRef);

  public readonly knapsackRuns = signal<KnapsackRun[]>([
    {
      type: 'python',
      label: 'Python',
      description: 'Pure Python implementation packaged as a standalone executable.',
      status: 'idle',
    },
    {
      type: 'hybrid',
      label: 'Hybrid',
      description: 'Python interface using rust code for the intensive calculation.',
      status: 'idle',
    },
    {
      type: 'rust',
      label: 'Rust',
      description: 'Pure rust implementation optimized for performance.',
      status: 'idle',
    },
  ]);

  public readonly telemetry = signal<SystemTelemetry>({
    cpuUsage: NaN,
    ramUsedMb: NaN,
    ramTotalMb: NaN,
    cpuTempC: NaN,
    uptime: 'N/A',
  });

  public ngOnInit(): void {
    this.telemetryService
      .getTelemetryStream(3000)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (data) => this.telemetry.set(data),
        error: (err) => console.error('Failed to load system telemetry:', err),
      });
  }

  public runKnapsack(type: AvailableKnapsacks): void {
    this.setKnapsackRunning(type);

    this.knapsackService
      .runKnapsack(type)
      .pipe(take(1), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result) => {
          this.knapsackRuns.update((runs) =>
            runs.map((run) =>
              run.type === type
                ? {
                    ...run,
                    status: result.success ? 'success' : 'error',
                    result,
                    error: result.success
                      ? undefined
                      : result.stderr || 'The executable returned an error.',
                  }
                : run,
            ),
          );
        },
        error: (error: unknown) => {
          console.error(`Failed to run ${type}:`, error);

          this.knapsackRuns.update((runs) =>
            runs.map((run) =>
              run.type === type
                ? {
                    ...run,
                    status: 'error',
                    error:
                      "Whoops, looks like someone else is using this feature. Wouldn't want to overheat my little Raspberry Pi would we?",
                  }
                : run,
            ),
          );
        },
      });
  }

  private setKnapsackRunning(type: AvailableKnapsacks): void {
    this.knapsackRuns.update((runs) =>
      runs.map((run) =>
        run.type === type
          ? {
              ...run,
              status: 'running',
              result: undefined,
              error: undefined,
            }
          : run,
      ),
    );
  }
}
