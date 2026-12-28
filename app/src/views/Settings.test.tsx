// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiProvider } from '../api/ApiContext';
import { dataLocationView, makeFakeApi, moveOutcome, moveProgress } from '../test/fakeApi';
import { Settings } from './Settings';

afterEach(cleanup);

function show(api = makeFakeApi()) {
  render(
    <ApiProvider api={api}>
      <Settings />
    </ApiProvider>,
  );
  return api;
}

const folderBox = () => screen.getByLabelText('New folder for the data');

describe('Settings: data location', () => {
  it('says where the database is, how big it is and how much room its drive has', async () => {
    show();
    expect(await screen.findByText('O:\\Syntrac\\data\\syntrac.db')).toBeTruthy();
    expect(screen.getByText('6.0 GB')).toBeTruthy();
    expect(screen.getByText('120.0 GB')).toBeTruthy();
  });

  it('says so when the free room is not known or the file is not where it should be', async () => {
    show(
      makeFakeApi({
        dataLocation: vi.fn(async () => dataLocationView({ driveFreeBytes: null, databaseFound: false })),
      }),
    );
    expect(await screen.findByText('Not known')).toBeTruthy();
    expect(screen.getByText(/not found there/)).toBeTruthy();
  });

  it('offers no move in a build that is not installed, and says why', async () => {
    show(makeFakeApi({ dataLocation: vi.fn(async () => dataLocationView({ moveAvailable: false })) }));
    expect(await screen.findByText(/only possible in an installed SYNTRAC/)).toBeTruthy();
    expect(screen.queryByLabelText('New folder for the data')).toBeNull();
  });

  it('cannot move until the folder has been checked', async () => {
    show();
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    expect((screen.getByRole('button', { name: 'Check the folder' }) as HTMLButtonElement).disabled).toBe(true);
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    expect((screen.getByRole('button', { name: 'Check the folder' }) as HTMLButtonElement).disabled).toBe(false);
    expect((screen.getByRole('button', { name: 'Move the data' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('checks first, says what a move would do, and then moves exactly the folder that was checked', async () => {
    const api = show();
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));

    expect(api.moveData).toHaveBeenCalledWith('D:\\Syntrac', true);
    expect(await screen.findByText(/will be copied to D:\\Syntrac\\data/)).toBeTruthy();

    api.moveData.mockResolvedValueOnce(moveOutcome({ state: 'moved', lines: ['Moved.'] }));
    await userEvent.click(screen.getByRole('button', { name: 'Move the data' }));

    expect(api.moveData).toHaveBeenLastCalledWith('D:\\Syntrac', false);
    expect(await screen.findByText(/The collector now keeps its data in the new folder/i)).toBeTruthy();
    expect(screen.getByText('Moved.')).toBeTruthy();
  });

  it('says when a database is already in the folder and nothing will be copied', async () => {
    const api = show();
    api.moveData.mockResolvedValueOnce(moveOutcome({ mode: 'use_existing' }));
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'J:\\Syntrac');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));

    expect(await screen.findByText(/already in J:\\Syntrac\\data.*nothing is copied/)).toBeTruthy();
  });

  it('takes the move away again when the folder text is changed after the check', async () => {
    show();
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));
    await screen.findByText(/will be copied/);

    await userEvent.type(folderBox(), '2');

    expect((screen.getByRole('button', { name: 'Move the data' }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.queryByText(/will be copied/)).toBeNull();
  });

  it('shows a refused folder as a problem and offers no move', async () => {
    const api = show();
    api.moveData.mockResolvedValueOnce(
      moveOutcome({ state: 'failed', mode: null, lines: ['A network folder is not allowed.'] }),
    );
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), '\\\\nas\\share');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));

    expect((await screen.findByRole('alert')).textContent).toContain('It did not work');
    expect(screen.getByText('A network folder is not allowed.')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Move the data' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('shows the step and how far it has got while a check runs, and the report once it is over', async () => {
    const api = show();
    let finish: (outcome: ReturnType<typeof moveOutcome>) => void = () => {};
    api.moveData.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
    api.moveProgress.mockResolvedValue(moveProgress({ label: 'Checking the current database' }));
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));

    expect(await screen.findByText('Checking the current database')).toBeTruthy();
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('33');

    finish(moveOutcome());
    expect(await screen.findByText(/will be copied to D:\\Syntrac\\data/)).toBeTruthy();
    expect(screen.queryByRole('progressbar')).toBeNull();
  });

  it('says it is starting when the script has not reported anything, and carries on when progress cannot be read', async () => {
    const api = show();
    api.moveData.mockImplementationOnce(() => new Promise(() => {}));
    api.moveProgress.mockRejectedValue(new Error('no file'));
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));

    expect(await screen.findByText('Starting…')).toBeTruthy();
    expect(screen.getByText(/so far/)).toBeTruthy();
  });

  it('does not show the step of an earlier run when a new one starts', async () => {
    const api = show();
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    api.moveProgress.mockResolvedValueOnce(moveProgress({ label: 'The earlier step' }));
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));
    await screen.findByText(/will be copied/);

    api.moveData.mockImplementationOnce(() => new Promise(() => {}));
    api.moveProgress.mockResolvedValue(null);
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));

    expect(await screen.findByText('Starting…')).toBeTruthy();
    expect(screen.queryByText('The earlier step')).toBeNull();
  });

  it('says plainly when the administrator prompt was declined', async () => {
    const api = show();
    await screen.findByText('O:\\Syntrac\\data\\syntrac.db');
    await userEvent.type(folderBox(), 'D:\\Syntrac');
    await userEvent.click(screen.getByRole('button', { name: 'Check the folder' }));
    await screen.findByText(/will be copied/);
    api.moveData.mockResolvedValueOnce(moveOutcome({ state: 'cancelled', lines: [] }));

    await userEvent.click(screen.getByRole('button', { name: 'Move the data' }));

    expect(await screen.findByText(/did not get permission, so nothing was changed/)).toBeTruthy();
  });
});
