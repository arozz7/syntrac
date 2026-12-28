// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { MoveProgress as Progress } from '../api/types';
import { moveProgress } from '../test/fakeApi';
import { MoveProgress, progressPercent } from './MoveProgress';

afterEach(cleanup);

const GB = 1024 ** 3;

function show(progress: Progress | null, elapsedSeconds = 0) {
  render(<MoveProgress progress={progress} elapsedSeconds={elapsedSeconds} />);
}

describe('progressPercent', () => {
  it('is the share done, rounded down', () => {
    expect(progressPercent(1, 3)).toBe(33);
    expect(progressPercent(0, 100)).toBe(0);
  });

  it('is unknown when the size is not known', () => {
    expect(progressPercent(5, 0)).toBeNull();
  });

  it('never claims to be finished: the step ends when the next one is announced', () => {
    expect(progressPercent(100, 100)).toBe(99);
    expect(progressPercent(300, 100)).toBe(99);
  });
});

describe('MoveProgress', () => {
  it('says which step it is on, how far, and for how long', () => {
    show(moveProgress({ label: 'Copying the database', doneBytes: 3 * GB, totalBytes: 6 * GB, estimate: false }), 91);

    expect(screen.getByText('Copying the database')).toBeTruthy();
    const bar = screen.getByRole('progressbar');
    expect(bar.getAttribute('aria-valuenow')).toBe('50');
    expect(screen.getByText(/50%/)).toBeTruthy();
    expect(screen.getByText(/3\.0 GB of 6\.0 GB/)).toBeTruthy();
    expect(screen.getByText(/1 min 31 s/)).toBeTruthy();
  });

  it('calls a figure that is only a guess "about", for example the integrity check', () => {
    show(
      moveProgress({ label: 'Checking the current database', doneBytes: 2 * GB, totalBytes: 6 * GB, estimate: true }),
    );

    expect(screen.getByText(/about 33%/)).toBeTruthy();
  });

  it('shows a bar with no number when the size is not known, and still says what it is doing', () => {
    show(moveProgress({ label: 'Stopping the service', doneBytes: 0, totalBytes: 0, estimate: false }), 4);

    expect(screen.getByText('Stopping the service')).toBeTruthy();
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBeNull();
    expect(screen.queryByText(/%/)).toBeNull();
  });

  it('says it is starting before the script has reported anything', () => {
    show(null, 2);

    expect(screen.getByText(/Starting/)).toBeTruthy();
    expect(screen.getByText(/2 s/)).toBeTruthy();
  });

  it('reassures that a slow disk is not a hang once it has been going a while', () => {
    show(moveProgress({ estimate: true }), 5 * 60);

    expect(screen.getByText(/still working/i)).toBeTruthy();
  });

  it('does not say that at the start', () => {
    show(moveProgress({ estimate: true }), 20);

    expect(screen.queryByText(/still working/i)).toBeNull();
  });
});
