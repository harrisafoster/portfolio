import { Service, inject } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable, interval, switchMap, startWith } from 'rxjs';
import { SystemTelemetry } from '@models/types/system-telemetry';

@Service()
export class TelemetryService {
  private http = inject(HttpClient);
  private apiUrl = '/api/telemetry';

  public getTelemetry(): Observable<SystemTelemetry> {
    return this.http.get<SystemTelemetry>(this.apiUrl);
  }

  public getTelemetryStream(intervalMs: number = 3000): Observable<SystemTelemetry> {
    return interval(intervalMs).pipe(
      startWith(0),
      switchMap(() => this.getTelemetry()),
    );
  }
}
