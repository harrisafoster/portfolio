import { LandingComponent } from './components/landing-component/landing.component';
import { Routes } from '@angular/router';

export const routes: Routes = [
  { path: 'landing', component: LandingComponent },
  { path: '', redirectTo: '/landing', pathMatch: 'full' }
];
