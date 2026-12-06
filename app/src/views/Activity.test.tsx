// @vitest-environment jsdom
import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiProvider } from '../api/ApiContext';
import { makeFakeApi } from '../test/fakeApi';
import { Activity } from './Activity';

afterEach(cleanup);

function show(api = makeFakeApi()) {
  render(
    <ApiProvider api={api}>
      <Activity />
    </ApiProvider>,
  );
  return api;
}

const card = (name: string) => within(screen.getByRole('region', { name }));

describe('Activity', () => {
  it('has a card per metric, each with the last minute next to the chosen range', async () => {
    show();
    for (const name of ['CPU', 'Memory', 'GPU', 'Network']) {
      expect(await screen.findByRole('region', { name })).toBeTruthy();
      const metric = card(name);
      expect(metric.getByText('Right now')).toBeTruthy();
      expect(metric.getByText('Over the last 15 min')).toBeTruthy();
    }
  });

  it('names the busiest programs of the last minute and of the range, which can differ', async () => {
    show();
    const cpu = await screen.findByRole('region', { name: 'CPU' });
    const [now, range] = within(cpu).getAllByRole('list');
    expect(
      within(now!)
        .getAllByRole('listitem')
        .map((row) => row.textContent),
    ).toEqual([expect.stringContaining('b.exe'), expect.stringContaining('a.exe')]);
    expect(within(range!).getAllByRole('listitem')[0]!.textContent).toContain('a.exe');
    expect(within(cpu).getByText('30.0%')).toBeTruthy();
    expect(within(cpu).getByText('21.0%')).toBeTruthy();
    expect(within(cpu).getByText('peak 40.0%')).toBeTruthy();
  });

  it('shows memory and network in human sizes', async () => {
    show();
    await screen.findByRole('region', { name: 'Memory' });
    expect(card('Memory').getByText('4.0 GB')).toBeTruthy();
    // The peak is the same in the last minute and in the range.
    expect(card('Memory').getAllByText('peak 6.0 GB')).toHaveLength(2);
    expect(card('Network').getByText('1.5 MB')).toBeTruthy();
  });

  it('says the GPU was not recorded, rather than idle, and says nothing used the network', async () => {
    show();
    await screen.findByRole('region', { name: 'GPU' });
    expect(card('GPU').getByText(/gpu use was not recorded in this window/i)).toBeTruthy();
    expect(card('GPU').getByText('toolx.exe')).toBeTruthy();
    expect(card('Network').getByText(/no network activity in this window/i)).toBeTruthy();
  });

  it('explains what the figures are a share of', async () => {
    show();
    expect(await screen.findByText(/right now is the last minute/i)).toBeTruthy();
    expect(card('CPU').getByText(/share of the whole machine/i)).toBeTruthy();
    expect(card('GPU').getByText(/share of the program.s busiest gpu engine/i)).toBeTruthy();
    expect(card('Memory').getByText(/physical memory/i)).toBeTruthy();
    expect(card('Network').getByText(/sent plus received/i)).toBeTruthy();
  });

  it('asks again for the range that is chosen and names it in the heading', async () => {
    const api = show();
    await screen.findByRole('region', { name: 'CPU' });
    expect(api.activity).toHaveBeenLastCalledWith(900);

    await userEvent.click(screen.getByRole('button', { name: '1 hour' }));

    expect(await screen.findAllByText('Over the last 1 hour')).toHaveLength(4);
    expect(api.activity).toHaveBeenLastCalledWith(3600);
  });

  it('says so when the data cannot be read', async () => {
    show(
      makeFakeApi({
        activity: vi.fn(async () => ({ state: 'error' as const, message: 'Could not read the data: boom' })),
      }),
    );
    expect((await screen.findAllByText(/could not read the data/i)).length).toBeGreaterThan(0);
  });
});
