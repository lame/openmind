import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { dayText } from '../../domain/days.ts';
import { firstDay, lastDay, monthAfter, monthOf, monthText } from '../../domain/months.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { SearchForm } from '../../parts/person-picker.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Onward, Row, Section, Stack } from '../../ui/page.tsx';
import { Sums } from './day-sums.tsx';
import { PagedSales } from './paged-sales.tsx';
import type { SalesPlace } from './place.ts';
import { SalesOfDay } from './sales-of-day.tsx';

interface All {
  readonly studioId: string;
  readonly place: SalesPlace;
  readonly today: string;
  readonly onGo: (place: SalesPlace) => void;
}

/** A search, or a month with its days, or one of these days. */
export function AllSales({ studioId, place, today, onGo }: All) {
  const texts = useMessages().salesPage;
  const { search, day, below } = place;
  const go = (more: SalesPlace) => {
    onGo({ show: 'all', ...more });
  };
  return (
    <>
      <SearchForm
        key={search}
        label={texts.findSale}
        value={search}
        onSearch={(typed) => {
          go(typed === '' ? {} : { search: typed });
        }}
      />
      {search !== undefined ? (
        <FoundSales studioId={studioId} search={search} below={below} onGo={go} />
      ) : day !== undefined ? (
        <>
          <ToMonth studioId={studioId} month={monthOf(day)} />
          <SalesOfDay
            studioId={studioId}
            day={day}
            today={today}
            below={below}
            onDay={(other) => {
              go({ day: other });
            }}
            onBelow={(number) => {
              go({ day, below: number });
            }}
          />
        </>
      ) : (
        <SalesOfMonth
          studioId={studioId}
          month={place.month ?? monthOf(today)}
          today={today}
          onGo={go}
        />
      )}
    </>
  );
}

function FoundSales({
  studioId,
  search,
  below,
  onGo,
}: {
  studioId: string;
  search: string;
  below: number | undefined;
  onGo: (place: SalesPlace) => void;
}) {
  const texts = useMessages().salesPage;
  return (
    <Section title={texts.found}>
      <Row>
        <Button
          quiet
          onPress={() => {
            onGo({});
          }}
        >
          {texts.byMonth}
        </Button>
      </Row>
      <PagedSales
        reading={useRead('/api/v1/desk/sales', {
          studio_id: studioId,
          search,
          ...(below !== undefined && { below }),
        })}
        nothing={texts.nothingFound}
        below={below}
        onBelow={(number) => {
          onGo({ search, below: number });
        }}
      />
    </Section>
  );
}

function ToMonth({ studioId, month }: { studioId: string; month: string }) {
  const language = useLanguage();
  const texts = useMessages().salesPage;
  return (
    <Onward>
      <Link to="/sales" search={{ studio: studioId, show: 'all', month }}>
        {texts.allOf(monthText(month, language))}
      </Link>
    </Onward>
  );
}

/** Each day in one line, with a way to its sales. */
function SalesOfMonth({
  studioId,
  month,
  today,
  onGo,
}: {
  studioId: string;
  month: string;
  today: string;
  onGo: (place: SalesPlace) => void;
}) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const reading = useRead('/api/v1/desk/sales/days', {
    studio_id: studioId,
    from: firstDay(month),
    to: lastDay(month),
  });
  const go = (months: 1 | -1) => () => {
    onGo({ month: monthAfter(month, months) });
  };
  return (
    <Section title={monthText(month, language)}>
      <Stack>
        <Row>
          <Button quiet onPress={go(-1)}>
            {texts.monthBefore}
          </Button>
          {month < monthOf(today) && (
            <Button quiet onPress={go(1)}>
              {texts.monthAfter}
            </Button>
          )}
        </Row>
        <Shown reading={reading}>
          {({ items }) =>
            items.length === 0 ? (
              <p>{texts.nothingInMonth}</p>
            ) : (
              <>
                <Sums days={items} />
                <List>
                  {items.map((one) => (
                    <Item key={`${one.day} ${one.currency}`}>
                      <Link to="/sales" search={{ studio: studioId, show: 'all', day: one.day }}>
                        {dayText(one.day, language)}
                      </Link>
                      <Sums days={[one]} />
                    </Item>
                  ))}
                </List>
              </>
            )
          }
        </Shown>
      </Stack>
    </Section>
  );
}
