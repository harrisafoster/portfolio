import { NgOptimizedImage } from '@angular/common';
import { Component, signal } from '@angular/core';
import { RouterOutlet } from '@angular/router';

@Component({
  selector: 'app-root',
  imports: [NgOptimizedImage],
  templateUrl: './app.html',
  styleUrl: './app.scss',
})
export class App {
  protected readonly title = signal('HarrisAFoster');
  name = signal('Harris Anthony Foster');
  profession = signal('Fullstack Developer');
  profileImg = signal('assets/images/profile_pic.jpg');

  public goToGithub(): void {
    window.open('https://github.com/harrisafoster', '_blank');
  }
}
