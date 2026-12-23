import { Card, Icon } from '@/components/ui';
import { cn } from '@/utils';

interface StatsCardProps {
  title: string;
  value: string | number;
  icon: string;
  trend?: {
    /** Growth in percent; 0 is neither good nor bad. */
    percent: number;
    label: string;
  };
  className?: string;
}

function trendLook(percent: number) {
  if (percent > 0) return { icon: 'trending_up', color: 'text-green-600' };
  if (percent < 0) return { icon: 'trending_down', color: 'text-red-600' };
  return { icon: 'trending_flat', color: 'text-text-sub dark:text-gray-400' };
}

export function StatsCard({ title, value, icon, trend, className }: StatsCardProps) {
  const look = trendLook(trend?.percent ?? 0);

  return (
    <Card variant="bordered" padding="md" className={cn('transition-all hover:shadow-md', className)}>
      <div className="flex items-center justify-between mb-3">
        <p className="text-text-sub dark:text-gray-400 text-sm font-medium">{title}</p>
        <div className="bg-primary/10 p-2 rounded-lg">
          <Icon name={icon} filled className="text-primary" size="md" />
        </div>
      </div>

      <p className="text-2xl font-bold text-text-main dark:text-white mb-1">{value}</p>

      {trend && (
        <div className="flex items-center gap-1 text-sm">
          <Icon name={look.icon} size="sm" className={look.color} />
          <span className={cn('font-medium', look.color)}>
            {trend.percent > 0 && '+'}
            {trend.percent}%
          </span>
          <span className="text-text-sub dark:text-gray-500 ml-1">{trend.label}</span>
        </div>
      )}
    </Card>
  );
}
