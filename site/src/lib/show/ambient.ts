import { Field } from './field/field';
import { Life } from './field/life';

const STAMP_AT = 1.08;
const MARK_IN = 0.55;
const BLINK_FROM = 0.62;
const STEP = 1 / 72;

export class Ambient {
  private readonly life: Life;
  private debt = 0;
  private lost = false;
  private broken = false;
  private burst: boolean;
  private width = 0;
  private height = 0;

  private constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly field: Field,
    intro: boolean,
  ) {
    this.life = new Life(field);
    this.burst = !intro;
    this.life.awake = !intro;
    canvas.addEventListener('webglcontextlost', (event) => {
      event.preventDefault();
      this.lost = true;
    });
    canvas.addEventListener('webglcontextrestored', () => {
      try {
        field.restore();
        this.lost = false;
        this.width = 0;
        this.size();
      } catch {
        this.broken = true;
      }
    });
    void document.fonts.ready.then(() => {
      if (!this.lost) field.refreshGlyphs();
    });
  }

  static start(canvas: HTMLCanvasElement, intro: boolean): Ambient | null {
    const field = Field.start(canvas);
    return field ? new Ambient(canvas, field, intro) : null;
  }

  get shown(): boolean {
    return this.burst;
  }

  size(): void {
    const width = document.documentElement.clientWidth;
    const height = this.canvas.clientHeight || innerHeight;
    if (this.lost || (width === this.width && Math.abs(height - this.height) <= 2)) return;
    this.field.resize(width, height, Math.min(devicePixelRatio || 1, 2));
    this.width = width;
    this.height = height;
    if (!this.burst) {
      this.field.markAt = [0.5, 0.54];
      this.field.markSize = Math.min(innerHeight * 0.42, width * 0.62);
      this.field.markFray = 0.06;
    }
  }

  pointer(x: number, y: number): void {
    this.life.pointer(x, y, this.width || 1, this.height || 1);
  }

  mood(hero: number, width: number): void {
    const m = this.life.mood;
    const inHero = hero < 1;
    m.low = inHero ? 1 - hero : 0;
    m.emit = inHero ? 1.25 : 1;
    m.glow = 0.62;
    m.gain = (inHero ? 1 : 0.9) * (width < 980 ? 0.72 : 1);
  }

  frame(dt: number, time: number, velocity: number, height: number): boolean {
    if (this.broken) throw new Error('the field could not be restored');
    const was = this.burst;
    if (!this.burst) this.intro(time);
    this.life.tick(dt, velocity, Math.max(1, height));
    this.debt += dt;
    if (this.debt >= STEP && !this.lost) {
      this.life.walk(this.debt, time);
      this.field.frame(this.debt, time);
      this.debt = 0;
    }
    return this.burst && !was;
  }

  private intro(time: number): void {
    const { field } = this;
    field.markOn = Math.min(1, time / MARK_IN);
    field.markFray = time > BLINK_FROM && Math.floor((time - BLINK_FROM) * 6) % 2 === 1 ? 0.16 : 0.05;
    if (time <= STAMP_AT) return;
    this.burst = true;
    field.stamp();
    field.markOn = 0;
    field.burst(0.5, 0.54, Math.max(1000, field.markSize * 3.4), [0.0, 0.14, 0.4]);
    this.life.awake = true;
  }
}
