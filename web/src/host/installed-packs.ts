// The packs the web version installed from the store, kept in the browser's
// IndexedDB so that they work offline (docs/06-architecture.md §8).

/** One file of a pack, as downloaded. */
export interface PackFile {
  path: string;
  bytes: Uint8Array;
}

export interface StoredPack {
  id: string;
  files: PackFile[];
}

const DATABASE = "bombtracker";
const PACKS = "packs";

function opened(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore(PACKS, { keyPath: "id" });
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

/** Runs `work` on the packs store and resolves with its request's result. */
async function withPacks<T>(
  mode: IDBTransactionMode,
  work: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  const database = await opened();
  return new Promise((resolve, reject) => {
    const transaction = database.transaction(PACKS, mode);
    const request = work(transaction.objectStore(PACKS));
    transaction.oncomplete = () => {
      database.close();
      resolve(request.result);
    };
    transaction.onerror = () => {
      database.close();
      reject(transaction.error);
    };
  });
}

export function storedPacks(): Promise<StoredPack[]> {
  return withPacks("readonly", (store) => store.getAll() as IDBRequest<StoredPack[]>);
}

export async function storedPack(id: string): Promise<StoredPack | null> {
  const found = await withPacks("readonly", (store) => store.get(id) as IDBRequest<StoredPack>);
  return found ?? null;
}

export async function storePack(pack: StoredPack): Promise<void> {
  await withPacks("readwrite", (store) => store.put(pack));
}

export async function forgetPack(id: string): Promise<void> {
  await withPacks("readwrite", (store) => store.delete(id));
}
