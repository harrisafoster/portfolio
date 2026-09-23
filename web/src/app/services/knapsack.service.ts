import { Service, inject } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable } from 'rxjs';
import { KnapSackResult } from '@models/types/knapsack-result';
import { AvailableKnapsacks } from '@models/types/available-knapsacks';

@Service()
export class KnapsackService {
  private http = inject(HttpClient);
  private apiUrl = '/api/knapsack';

  public runKnapsack(knapsackType: AvailableKnapsacks): Observable<KnapSackResult> {
    return this.http.post<KnapSackResult>(`${this.apiUrl}/${knapsackType}`, {});
  }
}
