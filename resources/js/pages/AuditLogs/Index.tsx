import AppLayout from '../../layouts/AppLayout';

interface Entry {
    id: number;
    action: string;
    user: string | null;
    subject_type: string | null;
    subject_id: number | null;
    changes: unknown;
    ip: string | null;
    created_at: string;
}

export default function Index({ entries }: { entries: Entry[] }) {
    return (
        <AppLayout title="Audit log">
            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">When</th>
                        <th className="px-4 py-2">Who</th>
                        <th className="px-4 py-2">Action</th>
                        <th className="px-4 py-2">Subject</th>
                        <th className="px-4 py-2">IP</th>
                    </tr>
                </thead>
                <tbody>
                    {entries.map((entry) => (
                        <tr key={entry.id} className="border-t border-slate-100 align-top">
                            <td className="px-4 py-2 whitespace-nowrap">
                                {new Date(entry.created_at).toLocaleString('en-GB')}
                            </td>
                            <td className="px-4 py-2">{entry.user ?? '—'}</td>
                            <td className="px-4 py-2 font-mono text-xs">{entry.action}</td>
                            <td className="px-4 py-2">
                                {entry.subject_type ? `${entry.subject_type} #${entry.subject_id}` : '—'}
                            </td>
                            <td className="px-4 py-2">{entry.ip}</td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </AppLayout>
    );
}
