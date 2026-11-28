import { historyItemPath, type DateGroup, type HistoryItem } from "./Gallery";
import GalleryCard from "./GalleryCard";
import Masonry from "./Masonry";

interface Props {
  groups: DateGroup[];
  galleryDir: string;
  thumbs: Record<string, string>;
  selected: Set<string>;
  onSelect: (id: string) => void;
  onOpen: (item: HistoryItem) => void;
  onLoadThumb: (item: HistoryItem) => void;
}

export default function GalleryGrid({ groups, galleryDir, thumbs, selected, onSelect, onOpen, onLoadThumb }: Props) {
  return (
    <div className="gallery-grid-scroll" aria-label="图库图片">
      {groups.map(group => (
        <section key={group.label} className="gallery-date-group">
          <h3 className="gallery-date-label">{group.label}</h3>
          <Masonry>
            {group.items.map(item => (
              <GalleryCard
                key={item.id}
                item={item}
                sourcePath={historyItemPath(galleryDir, item)}
                thumb={thumbs[item.id]}
                isSelected={selected.has(item.id)}
                onSelect={onSelect}
                onOpen={onOpen}
                onLoadThumb={onLoadThumb}
              />
            ))}
          </Masonry>
        </section>
      ))}
    </div>
  );
}
