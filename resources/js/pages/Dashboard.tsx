import AppLayout from '../layouts/AppLayout';

interface Props {
    stats: { contacts: number; mailboxes: number; members: number };
}

export default function Dashboard({ stats }: Props) {
    const tiles = [
        { label: 'Contacts', value: stats.contacts },
        { label: 'Mailboxes', value: stats.mailboxes },
        { label: 'Team members', value: stats.members },
    ];

    return (
        <AppLayout title="Dashboard">
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
                {tiles.map((tile) => (
                    <div key={tile.label} className="rounded-lg bg-white p-5 ring-1 ring-slate-200">
                        <p className="text-sm text-slate-500">{tile.label}</p>
                        <p className="mt-1 text-3xl font-semibold">{tile.value}</p>
                    </div>
                ))}
            </div>
        </AppLayout>
    );
}
